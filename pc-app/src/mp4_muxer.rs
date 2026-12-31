//! Pure-Rust lossless ISO-BMFF standard non-fragmented faststart MP4 muxer.
//! Converts YouTube adaptive H.264 video (ftypdash) + M4A audio (ftypdash) into a
//! 100% standard progressive MP4 (ftyp/moov[stts,ctts,stss,stsc,stsz,co64]/mdat)
//! with ~0.5s interleaved chunks — identical compatibility to `ffmpeg -c copy -movflags +faststart`
//! with ZERO external ffmpeg binary or crates. Prevents VLC fragmented-demux buffer deadlocks.

use anyhow::{bail, Result};

const INTERLEAVE_SEC: f64 = 0.5;

struct BoxSlice<'a> {
    btype: [u8; 4],
    hdr_len: usize,
    start: usize,
    end: usize,
    data: &'a [u8],
}

struct SampleRef<'a> {
    duration: u32,
    cto: i32,
    is_sync: bool,
    bytes: &'a [u8],
}

struct ChunkRef<'a> {
    start_sec: f64,
    is_audio: bool,
    first_sample_idx: usize,
    sample_count: usize,
    samples: &'a [SampleRef<'a>],
    // Resolved byte offset inside the final output file
    file_offset: u64,
}

#[derive(Default, Clone, Copy)]
struct TrackDefaults {
    duration: u32,
    size: u32,
    flags: u32,
}

fn read_u32_be(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off + 4)?;
    Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i32_be(b: &[u8], off: usize) -> Option<i32> {
    let s = b.get(off..off + 4)?;
    Some(i32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_u64_be(b: &[u8], off: usize) -> Option<u64> {
    let s = b.get(off..off + 8)?;
    Some(u64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

fn write_u32_be(b: &mut [u8], off: usize, val: u32) {
    if let Some(dst) = b.get_mut(off..off + 4) {
        dst.copy_from_slice(&val.to_be_bytes());
    }
}

fn write_u64_be(b: &mut [u8], off: usize, val: u64) {
    if let Some(dst) = b.get_mut(off..off + 8) {
        dst.copy_from_slice(&val.to_be_bytes());
    }
}

fn parse_boxes<'a>(buf: &'a [u8], start: usize, end: usize) -> Vec<BoxSlice<'a>> {
    let mut out = Vec::new();
    let mut pos = start;
    while pos + 8 <= end {
        let Some(raw_size) = read_u32_be(buf, pos) else {
            break;
        };
        let btype = [buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]];
        let (size, hdr_len) = if raw_size == 1 {
            let Some(ext) = read_u64_be(buf, pos + 8) else {
                break;
            };
            (ext as usize, 16usize)
        } else if raw_size == 0 {
            (end - pos, 8usize)
        } else {
            (raw_size as usize, 8usize)
        };
        if size < hdr_len || pos.saturating_add(size) > end {
            break;
        }
        out.push(BoxSlice {
            btype,
            hdr_len,
            start: pos,
            end: pos + size,
            data: &buf[pos..pos + size],
        });
        pos += size;
    }
    out
}

fn wrap_box(btype: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let total = 8u32.saturating_add(payload.len() as u32);
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&total.to_be_bytes());
    out.extend_from_slice(btype);
    out.extend_from_slice(payload);
    out
}

fn find_box_idx(boxes: &[BoxSlice<'_>], name: &[u8; 4]) -> Option<usize> {
    boxes.iter().position(|b| &b.btype == name)
}

fn read_mvhd_ts_dur(mvhd_payload: &[u8]) -> (u32, u64) {
    let Some(&ver) = mvhd_payload.first() else {
        return (0, 0);
    };
    if ver == 1 {
        let ts = read_u32_be(mvhd_payload, 20).unwrap_or(0);
        let dur = read_u64_be(mvhd_payload, 24).unwrap_or(0);
        (ts, dur)
    } else {
        let ts = read_u32_be(mvhd_payload, 12).unwrap_or(0);
        let dur = read_u32_be(mvhd_payload, 16).unwrap_or(0) as u64;
        (ts, dur)
    }
}

fn read_mdhd_timescale(trak_box: &BoxSlice<'_>) -> u32 {
    let children = parse_boxes(trak_box.data, trak_box.hdr_len, trak_box.data.len());
    let Some(mi) = find_box_idx(&children, b"mdia") else {
        return 0;
    };
    let mdia = &children[mi];
    let mchildren = parse_boxes(mdia.data, mdia.hdr_len, mdia.data.len());
    let Some(di) = find_box_idx(&mchildren, b"mdhd") else {
        return 0;
    };
    let mdhd = &mchildren[di];
    let payload = &mdhd.data[mdhd.hdr_len..];
    let Some(&ver) = payload.first() else {
        return 0;
    };
    if ver == 1 {
        read_u32_be(payload, 20).unwrap_or(0)
    } else {
        read_u32_be(payload, 12).unwrap_or(0)
    }
}

fn read_trex_defaults(trex_box: &BoxSlice<'_>) -> TrackDefaults {
    let p = &trex_box.data[trex_box.hdr_len..];
    TrackDefaults {
        duration: read_u32_be(p, 12).unwrap_or(0),
        size: read_u32_be(p, 16).unwrap_or(0),
        flags: read_u32_be(p, 20).unwrap_or(0),
    }
}

fn rescale_duration(dur: u64, src_ts: u32, dst_ts: u32) -> u64 {
    if src_ts == 0 || dst_ts == 0 || src_ts == dst_ts {
        return dur;
    }
    ((dur as u128) * (dst_ts as u128) / (src_ts as u128)) as u64
}

fn has_avcc_idr(sample: &[u8]) -> bool {
    let mut q = 0usize;
    while q + 4 < sample.len() {
        let Some(nlen) = read_u32_be(sample, q) else {
            break;
        };
        let nlen = nlen as usize;
        if nlen == 0 || q + 4 + nlen > sample.len() {
            break;
        }
        let nal_type = sample[q + 4] & 0x1F;
        if nal_type == 5 {
            return true;
        }
        q += 4 + nlen;
    }
    false
}

fn extract_samples<'a>(
    buf: &'a [u8],
    defaults: TrackDefaults,
    is_video: bool,
) -> Result<Vec<SampleRef<'a>>> {
    let top = parse_boxes(buf, 0, buf.len());
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < top.len() {
        if &top[i].btype != b"moof" {
            i += 1;
            continue;
        }
        let Some(mdat_box) = top.get(i + 1) else {
            break;
        };
        if &mdat_box.btype != b"mdat" {
            i += 1;
            continue;
        }
        let moof = &top[i];
        let moof_ch = parse_boxes(moof.data, moof.hdr_len, moof.data.len());
        let Some(tri) = find_box_idx(&moof_ch, b"traf") else {
            i += 2;
            continue;
        };
        let traf = &moof_ch[tri];
        let t_ch = parse_boxes(traf.data, traf.hdr_len, traf.data.len());

        let mut def = defaults;
        if let Some(fhi) = find_box_idx(&t_ch, b"tfhd") {
            let fh = &t_ch[fhi];
            let p = &fh.data[fh.hdr_len..];
            if p.len() >= 8 {
                let flags = u32::from_be_bytes([0, p[1], p[2], p[3]]);
                let mut cur = 8usize;
                if (flags & 0x00_0001) != 0 {
                    cur += 8;
                }
                if (flags & 0x00_0002) != 0 {
                    cur += 4;
                }
                if (flags & 0x00_0008) != 0 {
                    if let Some(d) = read_u32_be(p, cur) {
                        def.duration = d;
                    }
                    cur += 4;
                }
                if (flags & 0x00_0010) != 0 {
                    if let Some(sz) = read_u32_be(p, cur) {
                        def.size = sz;
                    }
                    cur += 4;
                }
                if (flags & 0x00_0020) != 0 {
                    if let Some(fl) = read_u32_be(p, cur) {
                        def.flags = fl;
                    }
                }
            }
        }

        let Some(rui) = find_box_idx(&t_ch, b"trun") else {
            i += 2;
            continue;
        };
        let trun = &t_ch[rui];
        let p = &trun.data[trun.hdr_len..];
        if p.len() < 8 {
            i += 2;
            continue;
        }
        let ver = p[0];
        let flags = u32::from_be_bytes([0, p[1], p[2], p[3]]);
        let count = read_u32_be(p, 4).unwrap_or(0) as usize;
        let mut cur = 8usize;

        let mut data_pos = mdat_box.start + mdat_box.hdr_len;
        if (flags & 0x00_0001) != 0 {
            if let Some(doff) = read_i32_be(p, cur) {
                let abs = (moof.start as i64) + (doff as i64);
                if abs >= (mdat_box.start + mdat_box.hdr_len) as i64 && abs <= mdat_box.end as i64 {
                    data_pos = abs as usize;
                }
            }
            cur += 4;
        }
        let first_flags = if (flags & 0x00_0004) != 0 {
            let ff = read_u32_be(p, cur);
            cur += 4;
            ff
        } else {
            None
        };

        for s_idx in 0..count {
            let dur = if (flags & 0x00_0100) != 0 {
                let v = read_u32_be(p, cur).unwrap_or(def.duration);
                cur += 4;
                v
            } else {
                def.duration
            };
            let sz = if (flags & 0x00_0200) != 0 {
                let v = read_u32_be(p, cur).unwrap_or(def.size);
                cur += 4;
                v
            } else {
                def.size
            };
            let sflags = if (flags & 0x00_0400) != 0 {
                let v = read_u32_be(p, cur).unwrap_or(def.flags);
                cur += 4;
                v
            } else if s_idx == 0 {
                first_flags.unwrap_or(def.flags)
            } else {
                def.flags
            };
            let cto = if (flags & 0x00_0800) != 0 {
                let v = if ver == 1 {
                    read_i32_be(p, cur).unwrap_or(0)
                } else {
                    read_u32_be(p, cur).unwrap_or(0) as i32
                };
                cur += 4;
                v
            } else {
                0
            };

            let sz_u = sz as usize;
            if data_pos.saturating_add(sz_u) > mdat_box.end {
                bail!("Truncated sample inside mdat (pos={data_pos}, sz={sz_u}, end={})", mdat_box.end);
            }
            let bytes = &buf[data_pos..data_pos + sz_u];
            data_pos += sz_u;

            let is_sync = if is_video {
                if (sflags & 0x0001_0000) == 0 && (flags & 0x00_0400 != 0 || (s_idx == 0 && first_flags.is_some())) {
                    true
                } else {
                    has_avcc_idr(bytes)
                }
            } else {
                true
            };
            out.push(SampleRef {
                duration: dur,
                cto,
                is_sync,
                bytes,
            });
        }
        i += 2;
    }
    Ok(out)
}

fn build_chunks<'a>(samples: &'a [SampleRef<'a>], timescale: u32, is_audio: bool) -> Vec<ChunkRef<'a>> {
    let mut chunks = Vec::new();
    if samples.is_empty() {
        return chunks;
    }
    let chunk_ticks = if timescale > 0 {
        ((timescale as f64) * INTERLEAVE_SEC).max(1.0) as u64
    } else {
        1
    };
    let mut idx = 0usize;
    let mut acc_ticks = 0u64;
    while idx < samples.len() {
        let start_idx = idx;
        let start_sec = if timescale > 0 {
            (acc_ticks as f64) / (timescale as f64)
        } else {
            0.0
        };
        let mut c_ticks = 0u64;
        while idx < samples.len() {
            c_ticks += samples[idx].duration as u64;
            idx += 1;
            if c_ticks >= chunk_ticks {
                break;
            }
        }
        chunks.push(ChunkRef {
            start_sec,
            is_audio,
            first_sample_idx: start_idx,
            sample_count: idx - start_idx,
            samples: &samples[start_idx..idx],
            file_offset: 0,
        });
        acc_ticks += c_ticks;
    }
    chunks
}

fn build_stts(samples: &[SampleRef<'_>]) -> Vec<u8> {
    let mut entries: Vec<(u32, u32)> = Vec::new();
    for s in samples {
        if let Some(last) = entries.last_mut() {
            if last.1 == s.duration {
                last.0 += 1;
                continue;
            }
        }
        entries.push((1, s.duration));
    }
    let mut p = Vec::with_capacity(8 + entries.len() * 8);
    p.extend_from_slice(&[0, 0, 0, 0]);
    p.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for (cnt, delta) in entries {
        p.extend_from_slice(&cnt.to_be_bytes());
        p.extend_from_slice(&delta.to_be_bytes());
    }
    wrap_box(b"stts", &p)
}

fn build_ctts(samples: &[SampleRef<'_>]) -> Option<Vec<u8>> {
    if !samples.iter().any(|s| s.cto != 0) {
        return None;
    }
    let has_neg = samples.iter().any(|s| s.cto < 0);
    let ver: u8 = if has_neg { 1 } else { 0 };
    let mut entries: Vec<(u32, i32)> = Vec::new();
    for s in samples {
        if let Some(last) = entries.last_mut() {
            if last.1 == s.cto {
                last.0 += 1;
                continue;
            }
        }
        entries.push((1, s.cto));
    }
    let mut p = Vec::with_capacity(8 + entries.len() * 8);
    p.extend_from_slice(&[ver, 0, 0, 0]);
    p.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for (cnt, off) in entries {
        p.extend_from_slice(&cnt.to_be_bytes());
        p.extend_from_slice(&off.to_be_bytes());
    }
    Some(wrap_box(b"ctts", &p))
}

fn build_stss(samples: &[SampleRef<'_>]) -> Option<Vec<u8>> {
    let mut syncs: Vec<u32> = Vec::new();
    for (i, s) in samples.iter().enumerate() {
        if s.is_sync {
            syncs.push((i + 1) as u32);
        }
    }
    if syncs.is_empty() || syncs.len() == samples.len() {
        return None;
    }
    let mut p = Vec::with_capacity(8 + syncs.len() * 4);
    p.extend_from_slice(&[0, 0, 0, 0]);
    p.extend_from_slice(&(syncs.len() as u32).to_be_bytes());
    for idx in syncs {
        p.extend_from_slice(&idx.to_be_bytes());
    }
    Some(wrap_box(b"stss", &p))
}

fn build_stsc(chunks: &[&ChunkRef<'_>]) -> Vec<u8> {
    let mut entries: Vec<(u32, u32, u32)> = Vec::new();
    for (i, c) in chunks.iter().enumerate() {
        let spc = c.sample_count as u32;
        if entries.last().map(|e| e.1 == spc).unwrap_or(false) {
            continue;
        }
        entries.push(((i + 1) as u32, spc, 1));
    }
    let mut p = Vec::with_capacity(8 + entries.len() * 12);
    p.extend_from_slice(&[0, 0, 0, 0]);
    p.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for (first, spc, sd_idx) in entries {
        p.extend_from_slice(&first.to_be_bytes());
        p.extend_from_slice(&spc.to_be_bytes());
        p.extend_from_slice(&sd_idx.to_be_bytes());
    }
    wrap_box(b"stsc", &p)
}

fn build_stsz(samples: &[SampleRef<'_>]) -> Vec<u8> {
    let mut p = Vec::with_capacity(12 + samples.len() * 4);
    p.extend_from_slice(&[0, 0, 0, 0]);
    p.extend_from_slice(&0u32.to_be_bytes()); // variable sample sizes
    p.extend_from_slice(&(samples.len() as u32).to_be_bytes());
    for s in samples {
        p.extend_from_slice(&(s.bytes.len() as u32).to_be_bytes());
    }
    wrap_box(b"stsz", &p)
}

fn build_co64(chunks: &[&ChunkRef<'_>]) -> Vec<u8> {
    let mut p = Vec::with_capacity(8 + chunks.len() * 8);
    p.extend_from_slice(&[0, 0, 0, 0]);
    p.extend_from_slice(&(chunks.len() as u32).to_be_bytes());
    for c in chunks {
        p.extend_from_slice(&c.file_offset.to_be_bytes());
    }
    wrap_box(b"co64", &p)
}

fn rebuild_stbl(stsd_box: &BoxSlice<'_>, samples: &[SampleRef<'_>], chunks: &[&ChunkRef<'_>], is_video: bool) -> Vec<u8> {
    let mut p = Vec::new();
    p.extend_from_slice(stsd_box.data);
    p.extend_from_slice(&build_stts(samples));
    if is_video {
        if let Some(ctts) = build_ctts(samples) {
            p.extend_from_slice(&ctts);
        }
        if let Some(stss) = build_stss(samples) {
            p.extend_from_slice(&stss);
        }
    }
    p.extend_from_slice(&build_stsc(chunks));
    p.extend_from_slice(&build_stsz(samples));
    p.extend_from_slice(&build_co64(chunks));
    wrap_box(b"stbl", &p)
}

fn rebuild_trak(
    trak_box: &BoxSlice<'_>,
    new_track_id: u32,
    new_dur_mvhd: u64,
    src_ts: u32,
    dst_ts: u32,
    samples: &[SampleRef<'_>],
    chunks: &[&ChunkRef<'_>],
    is_video: bool,
) -> Result<Vec<u8>> {
    let t_children = parse_boxes(trak_box.data, trak_box.hdr_len, trak_box.data.len());
    let mut p = Vec::new();

    for ch in &t_children {
        match &ch.btype {
            b"tkhd" => {
                let mut tk = ch.data.to_vec();
                let hdr = ch.hdr_len;
                if let Some(&ver) = tk.get(hdr) {
                    if ver == 1 {
                        write_u32_be(&mut tk, hdr + 20, new_track_id);
                        write_u64_be(&mut tk, hdr + 28, new_dur_mvhd);
                    } else {
                        write_u32_be(&mut tk, hdr + 12, new_track_id);
                        write_u32_be(&mut tk, hdr + 20, new_dur_mvhd.min(u32::MAX as u64) as u32);
                    }
                }
                p.extend_from_slice(&tk);
            }
            b"edts" => {
                let mut ed = ch.data.to_vec();
                let e_ch = parse_boxes(ch.data, ch.hdr_len, ch.data.len());
                if let Some(li) = find_box_idx(&e_ch, b"elst") {
                    let ls = e_ch[li].start;
                    let lhdr = e_ch[li].hdr_len;
                    let lend = e_ch[li].end;
                    let ver = ch.data.get(ls + lhdr).copied().unwrap_or(0);
                    let cnt = read_u32_be(ch.data, ls + lhdr + 4).unwrap_or(0) as usize;
                    let mut ep = ls + lhdr + 8;
                    for _ in 0..cnt {
                        if ver == 1 {
                            if ep + 20 > lend {
                                break;
                            }
                            if let Some(sd) = read_u64_be(ch.data, ep) {
                                write_u64_be(&mut ed, ep, rescale_duration(sd, src_ts, dst_ts));
                            }
                            ep += 20;
                        } else {
                            if ep + 12 > lend {
                                break;
                            }
                            if let Some(sd) = read_u32_be(ch.data, ep) {
                                let rs = rescale_duration(sd as u64, src_ts, dst_ts).min(u32::MAX as u64) as u32;
                                write_u32_be(&mut ed, ep, rs);
                            }
                            ep += 12;
                        }
                    }
                }
                p.extend_from_slice(&ed);
            }
            b"mdia" => {
                let m_ch = parse_boxes(ch.data, ch.hdr_len, ch.data.len());
                let mut mp = Vec::new();
                for mc in &m_ch {
                    if &mc.btype == b"minf" {
                        let minf_ch = parse_boxes(mc.data, mc.hdr_len, mc.data.len());
                        let mut minfp = Vec::new();
                        for fc in &minf_ch {
                            if &fc.btype == b"stbl" {
                                let stbl_ch = parse_boxes(fc.data, fc.hdr_len, fc.data.len());
                                let Some(si) = find_box_idx(&stbl_ch, b"stsd") else {
                                    bail!("Track stbl missing stsd");
                                };
                                minfp.extend_from_slice(&rebuild_stbl(&stbl_ch[si], samples, chunks, is_video));
                            } else {
                                minfp.extend_from_slice(fc.data);
                            }
                        }
                        mp.extend_from_slice(&wrap_box(b"minf", &minfp));
                    } else if &mc.btype == b"mdhd" {
                        let mut md = mc.data.to_vec();
                        let hdr = mc.hdr_len;
                        let total_dur: u64 = samples.iter().map(|s| s.duration as u64).sum();
                        if let Some(&ver) = md.get(hdr) {
                            if ver == 1 {
                                write_u64_be(&mut md, hdr + 24, total_dur);
                            } else {
                                write_u32_be(&mut md, hdr + 16, total_dur.min(u32::MAX as u64) as u32);
                            }
                        }
                        mp.extend_from_slice(&md);
                    } else {
                        mp.extend_from_slice(mc.data);
                    }
                }
                p.extend_from_slice(&wrap_box(b"mdia", &mp));
            }
            _ => p.extend_from_slice(ch.data),
        }
    }
    Ok(wrap_box(b"trak", &p))
}

fn patch_mvhd(mvhd_box: &BoxSlice<'_>, movie_dur: u64, next_track_id: u32) -> Vec<u8> {
    let mut out = mvhd_box.data.to_vec();
    let hdr = mvhd_box.hdr_len;
    if let Some(&ver) = out.get(hdr) {
        if ver == 1 {
            write_u64_be(&mut out, hdr + 24, movie_dur);
        } else {
            write_u32_be(&mut out, hdr + 16, movie_dur.min(u32::MAX as u64) as u32);
        }
    }
    if out.len() >= hdr + 4 {
        let off = out.len() - 4;
        write_u32_be(&mut out, off, next_track_id);
    }
    out
}

fn build_ftyp() -> Vec<u8> {
    let mut p = Vec::with_capacity(24);
    p.extend_from_slice(b"isom");
    p.extend_from_slice(&512u32.to_be_bytes());
    for brand in [b"isom", b"iso2", b"avc1", b"mp41"] {
        p.extend_from_slice(brand);
    }
    wrap_box(b"ftyp", &p)
}

fn build_moov(
    v_mvhd: &BoxSlice<'_>,
    v_trak: &BoxSlice<'_>,
    a_trak: &BoxSlice<'_>,
    movie_dur: u64,
    v_dur_mvhd: u64,
    a_dur_mvhd: u64,
    a_mvhd_ts: u32,
    v_mvhd_ts: u32,
    v_samples: &[SampleRef<'_>],
    a_samples: &[SampleRef<'_>],
    v_chunks: &[&ChunkRef<'_>],
    a_chunks: &[&ChunkRef<'_>],
) -> Result<Vec<u8>> {
    let mvhd = patch_mvhd(v_mvhd, movie_dur, 3);
    let vt = rebuild_trak(v_trak, 1, v_dur_mvhd, v_mvhd_ts, v_mvhd_ts, v_samples, v_chunks, true)?;
    let at = rebuild_trak(a_trak, 2, a_dur_mvhd, a_mvhd_ts, v_mvhd_ts, a_samples, a_chunks, false)?;
    let mut p = Vec::with_capacity(mvhd.len() + vt.len() + at.len());
    p.extend_from_slice(&mvhd);
    p.extend_from_slice(&vt);
    p.extend_from_slice(&at);
    Ok(wrap_box(b"moov", &p))
}

pub fn mux_fmp4(video_bytes: &[u8], audio_bytes: &[u8]) -> Result<Vec<u8>> {
    let v_top = parse_boxes(video_bytes, 0, video_bytes.len());
    let a_top = parse_boxes(audio_bytes, 0, audio_bytes.len());

    let Some(v_moov_i) = find_box_idx(&v_top, b"moov") else {
        bail!("Video stream is missing moov box");
    };
    let Some(a_moov_i) = find_box_idx(&a_top, b"moov") else {
        bail!("Audio stream is missing moov box");
    };

    let v_ch = parse_boxes(v_top[v_moov_i].data, v_top[v_moov_i].hdr_len, v_top[v_moov_i].data.len());
    let a_ch = parse_boxes(a_top[a_moov_i].data, a_top[a_moov_i].hdr_len, a_top[a_moov_i].data.len());

    let Some(v_mvhd_i) = find_box_idx(&v_ch, b"mvhd") else { bail!("Video moov missing mvhd"); };
    let Some(v_trak_i) = find_box_idx(&v_ch, b"trak") else { bail!("Video moov missing trak"); };
    let Some(a_mvhd_i) = find_box_idx(&a_ch, b"mvhd") else { bail!("Audio moov missing mvhd"); };
    let Some(a_trak_i) = find_box_idx(&a_ch, b"trak") else { bail!("Audio moov missing trak"); };

    let v_defaults = find_box_idx(&v_ch, b"mvex")
        .and_then(|i| {
            let mvex = &v_ch[i];
            let mch = parse_boxes(mvex.data, mvex.hdr_len, mvex.data.len());
            find_box_idx(&mch, b"trex").map(|ti| read_trex_defaults(&mch[ti]))
        })
        .unwrap_or_default();
    let a_defaults = find_box_idx(&a_ch, b"mvex")
        .and_then(|i| {
            let mvex = &a_ch[i];
            let mch = parse_boxes(mvex.data, mvex.hdr_len, mvex.data.len());
            find_box_idx(&mch, b"trex").map(|ti| read_trex_defaults(&mch[ti]))
        })
        .unwrap_or_default();

    let v_samples = extract_samples(video_bytes, v_defaults, true)?;
    let a_samples = extract_samples(audio_bytes, a_defaults, false)?;
    if v_samples.is_empty() || a_samples.is_empty() {
        bail!("Missing samples (video={}, audio={})", v_samples.len(), a_samples.len());
    }

    let (v_mvhd_ts, _) = read_mvhd_ts_dur(&v_ch[v_mvhd_i].data[v_ch[v_mvhd_i].hdr_len..]);
    let (a_mvhd_ts, _) = read_mvhd_ts_dur(&a_ch[a_mvhd_i].data[a_ch[a_mvhd_i].hdr_len..]);
    let v_media_ts = read_mdhd_timescale(&v_ch[v_trak_i]);
    let a_media_ts = read_mdhd_timescale(&a_ch[a_trak_i]);

    let v_total_ticks: u64 = v_samples.iter().map(|s| s.duration as u64).sum();
    let a_total_ticks: u64 = a_samples.iter().map(|s| s.duration as u64).sum();
    let v_dur_mvhd = rescale_duration(v_total_ticks, v_media_ts, v_mvhd_ts);
    let a_dur_mvhd = rescale_duration(a_total_ticks, a_media_ts, v_mvhd_ts);
    let movie_dur = v_dur_mvhd.max(a_dur_mvhd);

    let mut all_chunks = build_chunks(&v_samples, v_media_ts, false);
    all_chunks.extend(build_chunks(&a_samples, a_media_ts, true));
    all_chunks.sort_by(|x, y| {
        x.start_sec
            .total_cmp(&y.start_sec)
            .then_with(|| x.is_audio.cmp(&y.is_audio))
            .then_with(|| x.first_sample_idx.cmp(&y.first_sample_idx))
    });

    let ftyp = build_ftyp();
    let dummy_v: Vec<&ChunkRef<'_>> = all_chunks.iter().filter(|c| !c.is_audio).collect();
    let dummy_a: Vec<&ChunkRef<'_>> = all_chunks.iter().filter(|c| c.is_audio).collect();
    let moov_est = build_moov(
        &v_ch[v_mvhd_i],
        &v_ch[v_trak_i],
        &a_ch[a_trak_i],
        movie_dur,
        v_dur_mvhd,
        a_dur_mvhd,
        a_mvhd_ts,
        v_mvhd_ts,
        &v_samples,
        &a_samples,
        &dummy_v,
        &dummy_a,
    )?;

    // Exact mdat payload start (ftyp + moov + 16-byte extended-size mdat header)
    let mdat_header_len = 16usize;
    let mdat_data_start = (ftyp.len() + moov_est.len() + mdat_header_len) as u64;
    let mut cursor = mdat_data_start;
    let mut mdat_payload_len = 0u64;
    for c in &mut all_chunks {
        c.file_offset = cursor;
        let csize: u64 = c.samples.iter().map(|s| s.bytes.len() as u64).sum();
        cursor += csize;
        mdat_payload_len += csize;
    }

    let v_chunks: Vec<&ChunkRef<'_>> = all_chunks.iter().filter(|c| !c.is_audio).collect();
    let a_chunks: Vec<&ChunkRef<'_>> = all_chunks.iter().filter(|c| c.is_audio).collect();
    let moov = build_moov(
        &v_ch[v_mvhd_i],
        &v_ch[v_trak_i],
        &a_ch[a_trak_i],
        movie_dur,
        v_dur_mvhd,
        a_dur_mvhd,
        a_mvhd_ts,
        v_mvhd_ts,
        &v_samples,
        &a_samples,
        &v_chunks,
        &a_chunks,
    )?;
    if moov.len() != moov_est.len() {
        bail!("Internal moov size mismatch ({} != {})", moov.len(), moov_est.len());
    }

    let mdat_total_size = (mdat_header_len as u64) + mdat_payload_len;
    let total_out = ftyp.len() + moov.len() + (mdat_total_size as usize);
    let mut out = Vec::with_capacity(total_out);
    out.extend_from_slice(&ftyp);
    out.extend_from_slice(&moov);
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(b"mdat");
    out.extend_from_slice(&mdat_total_size.to_be_bytes());
    for c in &all_chunks {
        for s in c.samples {
            out.extend_from_slice(s.bytes);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_synth_fmp4(ts: u32, dur_ticks: u32, is_video: bool, payload: &[u8], cto: u32) -> Vec<u8> {
        let mut mvhd_p = vec![0u8; 100];
        write_u32_be(&mut mvhd_p, 12, ts);
        write_u32_be(&mut mvhd_p, 16, dur_ticks);
        write_u32_be(&mut mvhd_p, 96, 2);
        let mvhd = wrap_box(b"mvhd", &mvhd_p);

        let mut tkhd_p = vec![0u8; 84];
        write_u32_be(&mut tkhd_p, 12, 1);
        write_u32_be(&mut tkhd_p, 20, dur_ticks);
        let tkhd = wrap_box(b"tkhd", &tkhd_p);

        let mut mdhd_p = vec![0u8; 24];
        write_u32_be(&mut mdhd_p, 12, ts);
        write_u32_be(&mut mdhd_p, 16, dur_ticks);
        let mdhd = wrap_box(b"mdhd", &mdhd_p);

        let stsd_p = vec![0u8; 16];
        let stsd = wrap_box(b"stsd", &stsd_p);
        let empty = wrap_box(b"stts", &[0u8; 8]);
        let stbl = wrap_box(b"stbl", &[stsd, empty].concat());
        let minf = wrap_box(b"minf", &stbl);
        let mdia = wrap_box(b"mdia", &[mdhd, minf].concat());
        let trak = wrap_box(b"trak", &[tkhd, mdia].concat());

        let mut trex_p = vec![0u8; 24];
        write_u32_be(&mut trex_p, 4, 1);
        write_u32_be(&mut trex_p, 8, 1);
        let trex = wrap_box(b"trex", &trex_p);
        let mvex = wrap_box(b"mvex", &trex);
        let moov = wrap_box(b"moov", &[mvhd, trak, mvex].concat());

        let mut mfhd_p = vec![0u8; 8];
        write_u32_be(&mut mfhd_p, 4, 1);
        let mfhd = wrap_box(b"mfhd", &mfhd_p);

        let mut tfhd_p = vec![0u8; 12];
        tfhd_p[3] = 0x08;
        write_u32_be(&mut tfhd_p, 4, 1);
        write_u32_be(&mut tfhd_p, 8, dur_ticks);
        let tfhd = wrap_box(b"tfhd", &tfhd_p);

        let tfdt = wrap_box(b"tfdt", &[0u8; 8]);

        let flags: u32 = if is_video { 0x200 | 0x800 } else { 0x200 };
        let mut trun_p = vec![0u8; if is_video { 16 } else { 12 }];
        trun_p[1] = ((flags >> 16) & 0xFF) as u8;
        trun_p[2] = ((flags >> 8) & 0xFF) as u8;
        trun_p[3] = (flags & 0xFF) as u8;
        write_u32_be(&mut trun_p, 4, 1);
        write_u32_be(&mut trun_p, 8, payload.len() as u32);
        if is_video {
            write_u32_be(&mut trun_p, 12, cto);
        }
        let trun = wrap_box(b"trun", &trun_p);
        let traf = wrap_box(b"traf", &[tfhd, tfdt, trun].concat());
        let moof = wrap_box(b"moof", &[mfhd, traf].concat());
        let mdat = wrap_box(b"mdat", payload);

        let mut full = wrap_box(b"ftyp", b"dash\0\0\0\0dash");
        full.extend_from_slice(&moov);
        full.extend_from_slice(&moof);
        full.extend_from_slice(&mdat);
        full
    }

    #[test]
    fn test_mux_fmp4_merges_tracks_and_interleaves() {
        // AVCC IDR NAL (type 5)
        let v_sample = [0u8, 0, 0, 4, 0x65, 0xAA, 0xBB, 0xCC];
        let a_sample = [0xDEu8, 0xAD, 0xBE, 0xEF];
        let v = mk_synth_fmp4(24000, 1001, true, &v_sample, 2002);
        let a = mk_synth_fmp4(44100, 1024, false, &a_sample, 0);
        let out = mux_fmp4(&v, &a).unwrap();

        let top = parse_boxes(&out, 0, out.len());
        let top_types: Vec<[u8; 4]> = top.iter().map(|b| b.btype).collect();
        assert_eq!(top_types, vec![*b"ftyp", *b"moov", *b"mdat"]);
        assert!(find_box_idx(&top, b"moof").is_none(), "Must NOT contain moof (standard faststart MP4)");

        let moov = &top[1];
        let m_ch = parse_boxes(moov.data, moov.hdr_len, moov.data.len());
        assert!(find_box_idx(&m_ch, b"mvex").is_none(), "Must NOT contain mvex");
        let traks: Vec<&BoxSlice<'_>> = m_ch.iter().filter(|b| &b.btype == b"trak").collect();
        assert_eq!(traks.len(), 2);

        // Verify stts, ctts, stsc, stsz, co64 exist in video track
        let v_raw = traks[0].data;
        for atom in [b"stts", b"ctts", b"stsc", b"stsz", b"co64"] {
            assert!(v_raw.windows(4).any(|w| w == atom), "Missing {:?}", std::str::from_utf8(atom));
        }
        // Verify mdat payload contains both samples intact
        let mdat = &top[2];
        let mp = &mdat.data[mdat.hdr_len..];
        assert_eq!(mp.len(), v_sample.len() + a_sample.len());
        assert_eq!(&mp[..v_sample.len()], &v_sample);
        assert_eq!(&mp[v_sample.len()..], &a_sample);
    }
}
