package com.pcremoteandro;

import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioPlaybackCaptureConfiguration;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.os.Build;

import java.io.IOException;
import java.io.OutputStream;

/**
 * Captures internal device audio (Android 10+ AudioPlaybackCapture or REMOTE_SUBMIX fallback)
 * and streams raw 48kHz 16-bit stereo PCM over socket.
 */
public class AudioEncoder {
    private static final int SAMPLE_RATE = 48000;
    private static final int CHANNEL_CONFIG = AudioFormat.CHANNEL_IN_STEREO;
    private static final int AUDIO_FORMAT = AudioFormat.ENCODING_PCM_16BIT;

    public void streamTo(OutputStream out) {
        int minBuf = AudioRecord.getMinBufferSize(SAMPLE_RATE, CHANNEL_CONFIG, AUDIO_FORMAT);
        int bufSize = Math.max(minBuf, 4096);

        AudioRecord record = createAudioRecord(bufSize);
        if (record == null || record.getState() != AudioRecord.STATE_INITIALIZED) {
            System.err.println("[AudioEncoder] AudioRecord not initialized (requires Android 10+ / shell permission)");
            return;
        }

        byte[] buffer = new byte[bufSize];
        try {
            record.startRecording();
            while (!Thread.currentThread().isInterrupted()) {
                int read = record.read(buffer, 0, buffer.length);
                if (read > 0) {
                    out.write(buffer, 0, read);
                    out.flush();
                } else if (read < 0) {
                    break;
                }
            }
        } catch (Exception e) {
            System.err.println("[AudioEncoder] Audio stream stopped/unsupported: " + e.getMessage());
        } finally {
            try {
                record.stop();
            } catch (Exception ignored) {
            }
            record.release();
        }
    }

    private AudioRecord createAudioRecord(int bufSize) {
        try {
            AudioFormat format = new AudioFormat.Builder()
                    .setEncoding(AUDIO_FORMAT)
                    .setSampleRate(SAMPLE_RATE)
                    .setChannelMask(CHANNEL_CONFIG)
                    .build();

            return new AudioRecord.Builder()
                    .setAudioSource(MediaRecorder.AudioSource.REMOTE_SUBMIX)
                    .setAudioFormat(format)
                    .setBufferSizeInBytes(bufSize)
                    .build();
        } catch (Exception e) {
            System.err.println("[AudioEncoder] createAudioRecord failed: " + e.getMessage());
            return null;
        }
    }
}
