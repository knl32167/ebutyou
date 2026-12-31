package com.caygao.ebutyou.download;

import android.annotation.TargetApi;
import android.media.MediaCodec;
import android.media.MediaExtractor;
import android.media.MediaFormat;
import android.media.MediaMuxer;
import android.os.Build;

import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;

/**
 * Lossless compressed-track MP4 muxer (API 18+ isolated helper).
 * Keeping MediaExtractor/MediaMuxer in this separate class prevents VerifyError on Android 2.3 (API 10).
 */
@TargetApi(Build.VERSION_CODES.JELLY_BEAN_MR2)
public final class Mp4TrackMuxer {
    private static final int BUFFER_SIZE = 2 * 1024 * 1024;

    private Mp4TrackMuxer() {}

    public static void muxVideoAndAudio(File videoFile, File audioFile, File outMp4File) throws IOException {
        MediaExtractor videoExtractor = new MediaExtractor();
        MediaExtractor audioExtractor = new MediaExtractor();
        MediaMuxer muxer = null;
        boolean started = false;
        try {
            videoExtractor.setDataSource(videoFile.getAbsolutePath());
            int vTrackIdx = findTrack(videoExtractor, "video/");
            if (vTrackIdx < 0) {
                throw new IOException("Không tìm thấy track video trong tệp tải về");
            }
            videoExtractor.selectTrack(vTrackIdx);
            MediaFormat vFormat = videoExtractor.getTrackFormat(vTrackIdx);

            audioExtractor.setDataSource(audioFile.getAbsolutePath());
            int aTrackIdx = findTrack(audioExtractor, "audio/");
            if (aTrackIdx < 0) {
                throw new IOException("Không tìm thấy track audio trong tệp tải về");
            }
            audioExtractor.selectTrack(aTrackIdx);
            MediaFormat aFormat = audioExtractor.getTrackFormat(aTrackIdx);

            muxer = new MediaMuxer(outMp4File.getAbsolutePath(), MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
            int muxVideoTrack = muxer.addTrack(vFormat);
            int muxAudioTrack = muxer.addTrack(aFormat);
            muxer.start();
            started = true;

            ByteBuffer buffer = ByteBuffer.allocate(BUFFER_SIZE);
            MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
            // Interleave video & audio samples by presentationTimeUs for clean seeking in VLC/Android
            boolean hasV = readNext(videoExtractor, buffer, info) >= 0;
            int vSz = info.size; long vPts = info.presentationTimeUs; int vFlags = info.flags;
            ByteBuffer aBuf = ByteBuffer.allocate(256 * 1024);
            MediaCodec.BufferInfo aInfo = new MediaCodec.BufferInfo();
            boolean hasA = readNext(audioExtractor, aBuf, aInfo) >= 0;
            int aSz = aInfo.size; long aPts = aInfo.presentationTimeUs; int aFlags = aInfo.flags;

            while (hasV || hasA) {
                if (hasV && (!hasA || vPts <= aPts)) {
                    info.offset = 0; info.size = vSz; info.presentationTimeUs = vPts; info.flags = vFlags;
                    muxer.writeSampleData(muxVideoTrack, buffer, info);
                    videoExtractor.advance();
                    hasV = readNext(videoExtractor, buffer, info) >= 0;
                    vSz = info.size; vPts = info.presentationTimeUs; vFlags = info.flags;
                } else {
                    aInfo.offset = 0; aInfo.size = aSz; aInfo.presentationTimeUs = aPts; aInfo.flags = aFlags;
                    muxer.writeSampleData(muxAudioTrack, aBuf, aInfo);
                    audioExtractor.advance();
                    hasA = readNext(audioExtractor, aBuf, aInfo) >= 0;
                    aSz = aInfo.size; aPts = aInfo.presentationTimeUs; aFlags = aInfo.flags;
                }
            }
        } finally {
            try {
                videoExtractor.release();
            } catch (Throwable ignored) {
            }
            try {
                audioExtractor.release();
            } catch (Throwable ignored) {
            }
            if (muxer != null) {
                if (started) {
                    try {
                        muxer.stop();
                    } catch (Throwable ignored) {
                    }
                }
                try {
                    muxer.release();
                } catch (Throwable ignored) {
                }
            }
        }
    }

    private static int findTrack(MediaExtractor extractor, String mimePrefix) {
        int count = extractor.getTrackCount();
        for (int i = 0; i < count; i++) {
            MediaFormat fmt = extractor.getTrackFormat(i);
            String mime = fmt.getString(MediaFormat.KEY_MIME);
            if (mime != null && mime.startsWith(mimePrefix)) {
                return i;
            }
        }
        return -1;
    }

    private static int readNext(MediaExtractor extractor, ByteBuffer buffer, MediaCodec.BufferInfo info) {
        buffer.clear();
        int size = extractor.readSampleData(buffer, 0);
        if (size < 0) return -1;
        info.offset = 0;
        info.size = size;
        info.presentationTimeUs = extractor.getSampleTime();
        int sampleFlags = extractor.getSampleFlags();
        info.flags = ((sampleFlags & MediaExtractor.SAMPLE_FLAG_SYNC) != 0)
                ? MediaCodec.BUFFER_FLAG_KEY_FRAME : 0;
        return size;
    }
}
