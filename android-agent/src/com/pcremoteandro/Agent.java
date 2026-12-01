package com.pcremoteandro;

import android.net.LocalServerSocket;
import android.net.LocalSocket;

/**
 * PCREMOTEANDRO Android Agent
 * Launched via: CLASSPATH=/data/local/tmp/agent.jar app_process / com.pcremoteandro.Agent [width] [height] [fps] [bitrate]
 */
public class Agent {
    private static final String VIDEO_SOCKET = "pcremoteandro_video";
    private static final String CONTROL_SOCKET = "pcremoteandro_control";
    private static final String AUDIO_SOCKET = "pcremoteandro_audio";

    public static void main(String[] args) {
        int maxSize = Math.max(320, Math.min(4096, args.length > 0 ? Integer.parseInt(args[0]) : 1600));
        int fps = Math.max(15, Math.min(120, args.length > 2 ? Integer.parseInt(args[2]) : 60));
        int bitrate = Math.max(500_000, Math.min(50_000_000, args.length > 3 ? Integer.parseInt(args[3]) : 16_000_000));

        int[] initDims = ScreenEncoder.queryDisplayInfo(maxSize);
        System.out.println("[Agent] Starting PCREMOTEANDRO Agent raw=" + initDims[0] + "x" + initDims[1] + " enc=" + initDims[2] + "x" + initDims[3] + " @" + fps + "fps");

        try (LocalServerSocket videoServer = new LocalServerSocket(VIDEO_SOCKET);
             LocalServerSocket controlServer = new LocalServerSocket(CONTROL_SOCKET);
             LocalServerSocket audioServer = new LocalServerSocket(AUDIO_SOCKET)) {

            InputInjector injector = new InputInjector(initDims[0], initDims[1]);

            // Wait for control connection in background
            Thread controlThread = new Thread(() -> {
                try (LocalSocket ctrlSocket = controlServer.accept()) {
                    System.out.println("[Agent] Control client connected");
                    injector.runLoop(ctrlSocket.getInputStream());
                } catch (Exception e) {
                    System.err.println("[Agent] Control loop error: " + e.getMessage());
                }
            }, "ControlThread");
            controlThread.setDaemon(true);
            controlThread.start();

            // Wait for audio connection in background
            Thread audioThread = new Thread(() -> {
                try (LocalSocket audioSocket = audioServer.accept()) {
                    System.out.println("[Agent] Audio client connected");
                    new AudioEncoder().streamTo(audioSocket.getOutputStream());
                } catch (Exception e) {
                    System.err.println("[Agent] Audio loop error: " + e.getMessage());
                }
            }, "AudioThread");
            audioThread.setDaemon(true);
            audioThread.start();

            // Wait for video connection on main thread
            try (LocalSocket videoSocket = videoServer.accept()) {
                System.out.println("[Agent] Video client connected");
                ScreenEncoder encoder = new ScreenEncoder(maxSize, fps, bitrate, injector);
                encoder.streamTo(videoSocket.getOutputStream());
            }
        } catch (Exception e) {
            System.err.println("[Agent] Fatal error: " + e.getMessage());
            e.printStackTrace();
        } finally {
            DeviceControl.setScreenPower(true);
            System.out.println("[Agent] Stopped");
        }
    }
}
