package com.pcremoteandro;

import android.graphics.Rect;
import android.hardware.display.VirtualDisplay;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaFormat;
import android.os.Build;
import android.os.IBinder;
import android.view.Surface;

import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.ByteBuffer;

/**
 * Hardware H.264 screen encoder that maps full native display (rawW x rawH)
 * onto scaled encoder surface (encW x encH) without cropping/zooming.
 */
public class ScreenEncoder {
    private static final byte FLAG_FRAME = 0;
    private static final byte FLAG_CONFIG = 1;
    private static final byte FLAG_RESIZE = 2;

    private final int maxSize;
    private final int fps;
    private final int bitrate;
    private final InputInjector injector;

    public ScreenEncoder(int maxSize, int fps, int bitrate, InputInjector injector) {
        this.maxSize = maxSize;
        this.fps = fps;
        this.bitrate = bitrate;
        this.injector = injector;
    }

    /**
     * Returns [rawW, rawH, encW, encH].
     */
    public static int[] queryDisplayInfo(int maxSize) {
        int rawW = 1080;
        int rawH = 2400;
        try {
            Class<?> dmGlobal = Class.forName("android.hardware.display.DisplayManagerGlobal");
            Object dmg = dmGlobal.getDeclaredMethod("getInstance").invoke(null);
            Object info = dmGlobal.getDeclaredMethod("getDisplayInfo", int.class).invoke(dmg, 0);
            if (info != null) {
                Field fw = info.getClass().getField("logicalWidth");
                Field fh = info.getClass().getField("logicalHeight");
                rawW = fw.getInt(info);
                rawH = fh.getInt(info);
            }
        } catch (Exception e) {
            System.err.println("[ScreenEncoder] queryDisplayInfo fallback: " + e.getMessage());
        }

        int encW = rawW;
        int encH = rawH;
        if (maxSize > 0 && Math.max(rawW, rawH) > maxSize) {
            boolean landscape = rawW >= rawH;
            int major = maxSize;
            int minor = landscape
                    ? Math.round((float) rawH * maxSize / rawW)
                    : Math.round((float) rawW * maxSize / rawH);
            major = (major + 7) & ~7;
            minor = (minor + 7) & ~7;
            if (landscape) {
                encW = major;
                encH = minor;
            } else {
                encW = minor;
                encH = major;
            }
        } else {
            encW = (rawW + 7) & ~7;
            encH = (rawH + 7) & ~7;
        }
        return new int[]{rawW, rawH, encW, encH};
    }

    public void streamTo(OutputStream out) throws Exception {
        DataOutputStream dos = new DataOutputStream(out);
        int[] dims = queryDisplayInfo(maxSize);
        int rawW = dims[0];
        int rawH = dims[1];
        int encW = dims[2];
        int encH = dims[3];

        // InputInjector must use RAW logical display size for accurate touch coordinates
        injector.updateScreenSize(rawW, rawH);
        dos.writeInt(encW);
        dos.writeInt(encH);
        dos.flush();

        while (!Thread.currentThread().isInterrupted()) {
            boolean shouldContinue = encodeSession(dos, rawW, rawH, encW, encH);
            if (!shouldContinue) {
                break;
            }
            int[] next = queryDisplayInfo(maxSize);
            rawW = next[0];
            rawH = next[1];
            encW = next[2];
            encH = next[3];
            injector.updateScreenSize(rawW, rawH);

            dos.writeInt(8);
            dos.writeByte(FLAG_RESIZE);
            dos.writeInt(encW);
            dos.writeInt(encH);
            dos.flush();
        }
    }

    private MediaCodec configureEncoderWithFallback(int encW, int encH) throws IOException {
        MediaFormat primary = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, encW, encH);
        primary.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface);
        primary.setInteger(MediaFormat.KEY_BIT_RATE, bitrate);
        primary.setInteger(MediaFormat.KEY_FRAME_RATE, fps);
        primary.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1);
        if (Build.VERSION.SDK_INT >= 23) {
            primary.setInteger(MediaFormat.KEY_OPERATING_RATE, fps);
        }
        if (Build.VERSION.SDK_INT >= 29) {
            primary.setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0);
        }
        if (Build.VERSION.SDK_INT >= 30) {
            primary.setInteger(MediaFormat.KEY_LOW_LATENCY, 1);
        }
        primary.setInteger(MediaFormat.KEY_PRIORITY, 0);

        MediaCodec codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC);
        try {
            codec.configure(primary, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
            return codec;
        } catch (Exception firstErr) {
            System.err.println("[ScreenEncoder] Primary H.264 format rejected, using safe fallback: " + firstErr.getMessage());
            try {
                codec.release();
            } catch (Exception ignored) {
            }
            MediaFormat fallback = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, encW, encH);
            fallback.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface);
            fallback.setInteger(MediaFormat.KEY_BIT_RATE, Math.min(bitrate, 6_000_000));
            fallback.setInteger(MediaFormat.KEY_FRAME_RATE, Math.min(fps, 60));
            fallback.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2);

            MediaCodec safeCodec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC);
            safeCodec.configure(fallback, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
            return safeCodec;
        }
    }

    private boolean encodeSession(DataOutputStream dos, int rawW, int rawH, int encW, int encH) throws Exception {
        MediaCodec codec = configureEncoderWithFallback(encW, encH);
        Surface inputSurface = codec.createInputSurface();
        codec.start();

        IBinder displayToken = null;
        VirtualDisplay virtualDisplay = null;
        boolean orientationChanged = false;

        try {
            if (Build.VERSION.SDK_INT >= 34) {
                virtualDisplay = createVirtualDisplay(inputSurface, encW, encH);
            }
            if (virtualDisplay == null) {
                try {
                    displayToken = createSurfaceControlDisplay(inputSurface, rawW, rawH, encW, encH);
                } catch (Exception scErr) {
                    System.err.println("[ScreenEncoder] SurfaceControl fallback to VirtualDisplay: " + scErr.getMessage());
                    virtualDisplay = createVirtualDisplay(inputSurface, encW, encH);
                }
            }

            MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
            byte[] scratch = new byte[1024 * 512];
            long lastDimCheck = System.currentTimeMillis();

            while (!Thread.currentThread().isInterrupted()) {
                long now = System.currentTimeMillis();
                if (now - lastDimCheck >= 400) {
                    lastDimCheck = now;
                    int[] latest = queryDisplayInfo(maxSize);
                    if (latest[0] != rawW || latest[1] != rawH) {
                        orientationChanged = true;
                        break;
                    }
                }

                int outIndex = codec.dequeueOutputBuffer(info, 10_000);
                if (outIndex >= 0) {
                    ByteBuffer buf = codec.getOutputBuffer(outIndex);
                    if (buf != null && info.size > 0) {
                        buf.position(info.offset);
                        buf.limit(info.offset + info.size);
                        if (scratch.length < info.size) {
                            scratch = new byte[info.size];
                        }
                        buf.get(scratch, 0, info.size);

                        byte flags = (info.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0 ? FLAG_CONFIG : FLAG_FRAME;
                        dos.writeInt(info.size);
                        dos.writeByte(flags);
                        dos.write(scratch, 0, info.size);
                        dos.flush();
                    }
                    codec.releaseOutputBuffer(outIndex, false);
                    if ((info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) {
                        break;
                    }
                }
            }
        } catch (IOException ignored) {
            return false;
        } finally {
            codec.stop();
            codec.release();
            inputSurface.release();
            if (virtualDisplay != null) {
                virtualDisplay.release();
            }
            if (displayToken != null) {
                destroySurfaceControlDisplay(displayToken);
            }
        }
        return orientationChanged;
    }

    private VirtualDisplay createVirtualDisplay(Surface surface, int encW, int encH) {
        try {
            Class<?> dmGlobal = Class.forName("android.hardware.display.DisplayManagerGlobal");
            Method getInstance = dmGlobal.getDeclaredMethod("getInstance");
            Object dmg = getInstance.invoke(null);
            Method createVd = dmGlobal.getDeclaredMethod(
                    "createVirtualDisplay",
                    String.class, int.class, int.class, int.class, Surface.class
            );
            return (VirtualDisplay) createVd.invoke(dmg, "pcremoteandro", encW, encH, 0, surface);
        } catch (Exception e) {
            System.err.println("[ScreenEncoder] DisplayManagerGlobal fallback failed: " + e.getMessage());
            return null;
        }
    }

    private IBinder createSurfaceControlDisplay(Surface surface, int rawW, int rawH, int encW, int encH) throws Exception {
        Class<?> scClass = Class.forName("android.view.SurfaceControl");
        Method createDisplay = scClass.getDeclaredMethod("createDisplay", String.class, boolean.class);
        IBinder token = (IBinder) createDisplay.invoke(null, "pcremoteandro", false);

        Method openTx = scClass.getDeclaredMethod("openTransaction");
        Method closeTx = scClass.getDeclaredMethod("closeTransaction");
        Method setDisplaySurface = scClass.getDeclaredMethod("setDisplaySurface", IBinder.class, Surface.class);
        Method setDisplayProjection = scClass.getDeclaredMethod(
                "setDisplayProjection", IBinder.class, int.class, Rect.class, Rect.class);
        Method setDisplayLayerStack = scClass.getDeclaredMethod("setDisplayLayerStack", IBinder.class, int.class);

        openTx.invoke(null);
        try {
            setDisplaySurface.invoke(null, token, surface);
            Rect sourceRect = new Rect(0, 0, rawW, rawH);
            Rect destRect = new Rect(0, 0, encW, encH);
            setDisplayProjection.invoke(null, token, 0, sourceRect, destRect);
            setDisplayLayerStack.invoke(null, token, 0);
        } finally {
            closeTx.invoke(null);
        }
        return token;
    }

    private void destroySurfaceControlDisplay(IBinder token) {
        try {
            Class<?> scClass = Class.forName("android.view.SurfaceControl");
            Method destroy = scClass.getDeclaredMethod("destroyDisplay", IBinder.class);
            destroy.invoke(null, token);
        } catch (Exception ignored) {
        }
    }
}
