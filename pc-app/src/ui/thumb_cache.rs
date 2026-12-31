//! Bounded async thumbnail & circular avatar cache:
//! - Shared Tokio runtime + Semaphore(6) (zero per-image OS thread/runtime storms)
//! - Off-thread downscaling (<= 480x270 thumbs, 72x72 circular avatars)
//! - Per-frame GPU upload budget (MAX_UPLOADS_PER_FRAME = 3) for zero scroll hitches
//! - Aspect-ratio-preserving (`object-fit: cover`) UV helper

use eframe::egui;
use image::imageops::FilterType;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

const MAX_CAPACITY: usize = 240;
const MAX_CONCURRENT_FETCH: usize = 6;
const MAX_UPLOADS_PER_FRAME: usize = 3;
const THUMB_MAX_W: u32 = 480;
const THUMB_MAX_H: u32 = 270;
const AVATAR_SIZE: u32 = 72;

pub struct ThumbCache {
    client: reqwest::Client,
    local_port: u16,
    rt: tokio::runtime::Handle,
    sem: Arc<tokio::sync::Semaphore>,
    textures: HashMap<String, (egui::TextureHandle, [u32; 2])>,
    order: VecDeque<String>,
    inflight: HashSet<String>,
    failed: HashSet<String>,
    tx: Sender<(String, Option<egui::ColorImage>)>,
    rx: Receiver<(String, Option<egui::ColorImage>)>,
}

impl ThumbCache {
    pub fn new(client: reqwest::Client, local_port: u16, rt: tokio::runtime::Handle) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            client,
            local_port,
            rt,
            sem: Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENT_FETCH)),
            textures: HashMap::new(),
            order: VecDeque::new(),
            inflight: HashSet::new(),
            failed: HashSet::new(),
            tx,
            rx,
        }
    }

    /// Uploads at most `MAX_UPLOADS_PER_FRAME` decoded textures per frame so GPU uploads never hitch scrolling.
    pub fn poll_uploads(&mut self, ctx: &egui::Context) {
        let mut uploaded = 0usize;
        while uploaded < MAX_UPLOADS_PER_FRAME {
            match self.rx.try_recv() {
                Ok((key, img_opt)) => {
                    self.inflight.remove(&key);
                    if let Some(img) = img_opt {
                        let sz = [img.size[0] as u32, img.size[1] as u32];
                        let handle = ctx.load_texture(format!("thumb_{key}"), img, egui::TextureOptions::LINEAR);
                        let real_sz = {
                            let hs = handle.size();
                            if hs[0] > 0 && hs[1] > 0 {
                                [hs[0] as u32, hs[1] as u32]
                            } else {
                                sz
                            }
                        };
                        self.textures.insert(key.clone(), (handle, real_sz));
                        self.order.retain(|k| k != &key);
                        self.order.push_back(key);
                        while self.order.len() > MAX_CAPACITY {
                            if let Some(old) = self.order.pop_front() {
                                self.textures.remove(&old);
                            }
                        }
                        uploaded += 1;
                    } else {
                        self.failed.insert(key);
                    }
                }
                Err(_) => break,
            }
        }
        if uploaded >= MAX_UPLOADS_PER_FRAME {
            ctx.request_repaint();
        }
    }

    #[allow(dead_code)]
    pub fn get_or_fetch(&mut self, ctx: &egui::Context, key: &str, url: &str, video_id: &str) -> Option<egui::TextureId> {
        self.get_or_fetch_sized(ctx, key, url, video_id).map(|(id, _)| id)
    }

    pub fn get_or_fetch_sized(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        url: &str,
        video_id: &str,
    ) -> Option<(egui::TextureId, [u32; 2])> {
        self.get_or_fetch_inner(ctx, key, url, video_id, false)
    }

    pub fn get_or_fetch_circle(&mut self, ctx: &egui::Context, key: &str, url: &str) -> Option<egui::TextureId> {
        if url.trim().is_empty() {
            return None;
        }
        self.get_or_fetch_inner(ctx, key, url, "", true).map(|(id, _)| id)
    }

    fn get_or_fetch_inner(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        url: &str,
        video_id: &str,
        circular: bool,
    ) -> Option<(egui::TextureId, [u32; 2])> {
        if key.is_empty() {
            return None;
        }
        if let Some((tex, sz)) = self.textures.get(key) {
            return Some((tex.id(), *sz));
        }
        if self.inflight.contains(key) || self.failed.contains(key) {
            return None;
        }
        let target_url = if !url.is_empty() {
            url.to_string()
        } else if !video_id.is_empty() {
            format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")
        } else {
            return None;
        };
        let fallback_url = if !video_id.is_empty() && self.local_port > 0 {
            format!("http://127.0.0.1:{}/api/thumb/{video_id}", self.local_port)
        } else {
            String::new()
        };

        self.inflight.insert(key.to_string());
        let client = self.client.clone();
        let sem = self.sem.clone();
        let tx = self.tx.clone();
        let key_owned = key.to_string();
        let ctx_c = ctx.clone();

        self.rt.spawn(async move {
            let _permit = match sem.acquire_owned().await {
                Ok(p) => p,
                Err(_) => {
                    let _ = tx.send((key_owned, None));
                    ctx_c.request_repaint();
                    return;
                }
            };

            let fetch_bytes = |u: &str| {
                let c = client.clone();
                let u_s = u.to_string();
                async move {
                    let resp = c
                        .get(&u_s)
                        .timeout(std::time::Duration::from_secs(7))
                        .send()
                        .await
                        .ok()?;
                    if !resp.status().is_success() {
                        return None;
                    }
                    let b = resp.bytes().await.ok()?;
                    if b.len() < 128 {
                        None
                    } else {
                        Some(b.to_vec())
                    }
                }
            };

            let bytes = match fetch_bytes(&target_url).await {
                Some(b) => Some(b),
                None if !fallback_url.is_empty() => fetch_bytes(&fallback_url).await,
                None => None,
            };

            let color_img = match bytes {
                Some(raw) => tokio::task::spawn_blocking(move || decode_and_prepare(&raw, circular))
                    .await
                    .ok()
                    .flatten(),
                None => None,
            };

            let _ = tx.send((key_owned, color_img));
            ctx_c.request_repaint();
        });

        None
    }
}

fn decode_and_prepare(raw: &[u8], circular: bool) -> Option<egui::ColorImage> {
    let dyn_img = image::load_from_memory(raw).ok()?;
    let rgba = if circular {
        let mut src = dyn_img.to_rgba8();
        let (w, h) = src.dimensions();
        let side = w.min(h).max(1);
        let ox = (w - side) / 2;
        let oy = (h - side) / 2;
        let cropped = image::imageops::crop_imm(&mut src, ox, oy, side, side).to_image();
        let mut small = if side > AVATAR_SIZE {
            image::imageops::resize(&cropped, AVATAR_SIZE, AVATAR_SIZE, FilterType::Triangle)
        } else {
            cropped
        };
        let s = small.width();
        let r = (s as f32) * 0.5;
        for (x, y, px) in small.enumerate_pixels_mut() {
            let dx = (x as f32) + 0.5 - r;
            let dy = (y as f32) + 0.5 - r;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > r {
                px.0[3] = 0;
            } else if dist > r - 1.2 {
                let alpha = ((r - dist) / 1.2).clamp(0.0, 1.0);
                px.0[3] = ((px.0[3] as f32) * alpha) as u8;
            }
        }
        small
    } else {
        let (w, h) = (dyn_img.width(), dyn_img.height());
        let (nw, nh) = fit_within_bounds(w, h, THUMB_MAX_W, THUMB_MAX_H);
        if nw < w || nh < h {
            dyn_img.resize_exact(nw, nh, FilterType::Triangle).to_rgba8()
        } else {
            dyn_img.to_rgba8()
        }
    };
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

pub fn fit_within_bounds(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 || (w <= max_w && h <= max_h) {
        return (w.max(1), h.max(1));
    }
    let scale = (max_w as f32 / w as f32).min(max_h as f32 / h as f32);
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    (nw, nh)
}

/// Computes `object-fit: cover` UV crop rect so images keep their true aspect ratio without stretching.
pub fn cover_uv(tex_size: [u32; 2], dst_size: egui::Vec2) -> egui::Rect {
    let tw = tex_size[0] as f32;
    let th = tex_size[1] as f32;
    if tw <= 0.0 || th <= 0.0 || dst_size.x <= 0.0 || dst_size.y <= 0.0 {
        return egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    }
    let tex_aspect = tw / th;
    let dst_aspect = dst_size.x / dst_size.y;
    if (tex_aspect - dst_aspect).abs() < 0.005 {
        return egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    }
    if tex_aspect > dst_aspect {
        let u_pad = (1.0 - dst_aspect / tex_aspect) * 0.5;
        egui::Rect::from_min_max(egui::pos2(u_pad, 0.0), egui::pos2(1.0 - u_pad, 1.0))
    } else {
        let v_pad = (1.0 - tex_aspect / dst_aspect) * 0.5;
        egui::Rect::from_min_max(egui::pos2(0.0, v_pad), egui::pos2(1.0, 1.0 - v_pad))
    }
}

/// Paints an aspect-ratio-preserving (`cover`) image clipped cleanly to `rounding`.
pub fn paint_cover_image(
    ui: &egui::Ui,
    rect: egui::Rect,
    tex_id: egui::TextureId,
    tex_size: [u32; 2],
    rounding: egui::Rounding,
) {
    let uv = cover_uv(tex_size, rect.size());
    let sized = egui::load::SizedTexture::new(
        tex_id,
        egui::Vec2::new(tex_size[0].max(1) as f32, tex_size[1].max(1) as f32),
    );
    egui::Image::from_texture(sized)
        .uv(uv)
        .rounding(rounding)
        .paint_at(ui, rect);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cover_uv_preserves_aspect_ratio() {
        let uv43 = cover_uv([480, 360], egui::Vec2::new(320.0, 180.0));
        assert!((uv43.min.x - 0.0).abs() < 1e-4 && (uv43.max.x - 1.0).abs() < 1e-4);
        assert!((uv43.min.y - 0.125).abs() < 1e-4 && (uv43.max.y - 0.875).abs() < 1e-4);

        let uv169 = cover_uv([1280, 720], egui::Vec2::new(320.0, 180.0));
        assert!((uv169.min.x - 0.0).abs() < 1e-4 && (uv169.max.x - 1.0).abs() < 1e-4);
        assert!((uv169.min.y - 0.0).abs() < 1e-4 && (uv169.max.y - 1.0).abs() < 1e-4);

        let uv916 = cover_uv([1080, 1920], egui::Vec2::new(320.0, 180.0));
        assert!((uv916.min.x - 0.0).abs() < 1e-4 && (uv916.max.x - 1.0).abs() < 1e-4);
        assert!((uv916.min.y + uv916.max.y - 1.0).abs() < 1e-4);
        assert!(uv916.min.y > 0.3 && uv916.max.y < 0.7);

        let uv219 = cover_uv([2560, 1080], egui::Vec2::new(320.0, 180.0));
        assert!((uv219.min.y - 0.0).abs() < 1e-4 && (uv219.max.y - 1.0).abs() < 1e-4);
        assert!((uv219.min.x + uv219.max.x - 1.0).abs() < 1e-4);
        assert!(uv219.min.x > 0.1 && uv219.max.x < 0.9);
    }

    #[test]
    fn test_downscale_preserves_aspect_and_bounds() {
        assert_eq!(fit_within_bounds(1280, 720, 480, 270), (480, 270));
        assert_eq!(fit_within_bounds(480, 360, 480, 270), (360, 270));
        assert_eq!(fit_within_bounds(320, 180, 480, 270), (320, 180));
        assert_eq!(fit_within_bounds(1080, 1920, 480, 270), (152, 270));
    }
}
