package com.pcremoteandro;

import android.os.Build;
import android.os.SystemClock;
import android.view.InputDevice;
import android.view.InputEvent;
import android.view.KeyEvent;
import android.view.MotionEvent;

import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Method;

/**
 * Multi-touch & key event injector using Android InputManager via reflection.
 * Supports up to 10 simultaneous pointers (pointerId 0..9).
 */
public class InputInjector {
    private static final int MAX_POINTERS = 10;
    private static final int INJECT_INPUT_EVENT_MODE_ASYNC = 0;

    private static final byte PKT_TOUCH = 0x01;
    private static final byte PKT_KEY = 0x02;
    private static final byte PKT_POWER = 0x03;

    private static final byte ACTION_DOWN = 0;
    private static final byte ACTION_UP = 1;
    private static final byte ACTION_MOVE = 2;

    private final Object inputManager;
    private final Method injectMethod;

    private volatile int screenWidth;
    private volatile int screenHeight;

    private final boolean[] active = new boolean[MAX_POINTERS];
    private final float[] pointerX = new float[MAX_POINTERS];
    private final float[] pointerY = new float[MAX_POINTERS];
    private long lastDownTime = 0;

    public InputInjector(int width, int height) throws Exception {
        this.screenWidth = width;
        this.screenHeight = height;

        Class<?> imClass;
        if (Build.VERSION.SDK_INT >= 34) {
            imClass = Class.forName("android.hardware.input.InputManagerGlobal");
        } else {
            imClass = Class.forName("android.hardware.input.InputManager");
        }
        Method getInstance = imClass.getDeclaredMethod("getInstance");
        this.inputManager = getInstance.invoke(null);
        this.injectMethod = imClass.getDeclaredMethod("injectInputEvent", InputEvent.class, int.class);
    }

    public void updateScreenSize(int width, int height) {
        this.screenWidth = width;
        this.screenHeight = height;
    }

    public void runLoop(InputStream in) {
        DataInputStream dis = new DataInputStream(in);
        try {
            while (!Thread.currentThread().isInterrupted()) {
                byte type = dis.readByte();
                if (type == PKT_TOUCH) {
                    byte action = dis.readByte();
                    int pointerId = dis.readUnsignedByte();
                    float normX = dis.readFloat();
                    float normY = dis.readFloat();
                    if (pointerId >= 0 && pointerId < MAX_POINTERS) {
                        handleTouch(action, pointerId, normX, normY);
                    }
                } else if (type == PKT_KEY) {
                    int keyCode = dis.readInt();
                    byte action = dis.readByte();
                    injectKey(keyCode, action == ACTION_DOWN ? KeyEvent.ACTION_DOWN : KeyEvent.ACTION_UP);
                } else if (type == PKT_POWER) {
                    byte mode = dis.readByte();
                    DeviceControl.setScreenPower(mode != 0);
                }
            }
        } catch (EOFException ignored) {
            // Client disconnected
        } catch (IOException e) {
            System.err.println("[InputInjector] IO error: " + e.getMessage());
        } finally {
            releaseAllPointers();
        }
    }

    private synchronized void handleTouch(byte action, int pointerId, float normX, float normY) {
        float px = Math.max(0f, Math.min(1f, normX)) * screenWidth;
        float py = Math.max(0f, Math.min(1f, normY)) * screenHeight;
        long now = SystemClock.uptimeMillis();

        int countBefore = countActive();

        if (action == ACTION_DOWN) {
            active[pointerId] = true;
            pointerX[pointerId] = px;
            pointerY[pointerId] = py;
            if (countBefore == 0) {
                lastDownTime = now;
                injectMotion(now, MotionEvent.ACTION_DOWN, pointerId);
            } else {
                int idx = indexOfPointer(pointerId);
                int masked = MotionEvent.ACTION_POINTER_DOWN | (idx << MotionEvent.ACTION_POINTER_INDEX_SHIFT);
                injectMotion(now, masked, pointerId);
            }
        } else if (action == ACTION_MOVE) {
            if (!active[pointerId]) {
                return;
            }
            pointerX[pointerId] = px;
            pointerY[pointerId] = py;
            injectMotion(now, MotionEvent.ACTION_MOVE, pointerId);
        } else if (action == ACTION_UP) {
            if (!active[pointerId]) {
                return;
            }
            pointerX[pointerId] = px;
            pointerY[pointerId] = py;
            if (countBefore <= 1) {
                injectMotion(now, MotionEvent.ACTION_UP, pointerId);
                active[pointerId] = false;
            } else {
                int idx = indexOfPointer(pointerId);
                int masked = MotionEvent.ACTION_POINTER_UP | (idx << MotionEvent.ACTION_POINTER_INDEX_SHIFT);
                injectMotion(now, masked, pointerId);
                active[pointerId] = false;
            }
        }
    }

    private void injectMotion(long eventTime, int androidAction, int targetPointerId) {
        int count = countActive();
        if (count == 0) return;

        MotionEvent.PointerProperties[] props = new MotionEvent.PointerProperties[count];
        MotionEvent.PointerCoords[] coords = new MotionEvent.PointerCoords[count];

        int idx = 0;
        for (int id = 0; id < MAX_POINTERS; id++) {
            if (!active[id]) continue;
            MotionEvent.PointerProperties p = new MotionEvent.PointerProperties();
            p.id = id;
            p.toolType = MotionEvent.TOOL_TYPE_FINGER;
            props[idx] = p;

            MotionEvent.PointerCoords c = new MotionEvent.PointerCoords();
            c.x = pointerX[id];
            c.y = pointerY[id];
            c.pressure = 1.0f;
            c.size = 1.0f;
            coords[idx] = c;
            idx++;
        }

        MotionEvent ev = MotionEvent.obtain(
                lastDownTime,
                eventTime,
                androidAction,
                count,
                props,
                coords,
                0,
                0,
                1.0f,
                1.0f,
                0,
                0,
                InputDevice.SOURCE_TOUCHSCREEN,
                0
        );
        try {
            injectMethod.invoke(inputManager, ev, INJECT_INPUT_EVENT_MODE_ASYNC);
        } catch (Exception e) {
            System.err.println("[InputInjector] injectMotion failed: " + e.getMessage());
        } finally {
            ev.recycle();
        }
    }

    private void injectKey(int keyCode, int action) {
        long now = SystemClock.uptimeMillis();
        KeyEvent ev = new KeyEvent(now, now, action, keyCode, 0, 0, -1, 0, 0, InputDevice.SOURCE_KEYBOARD);
        try {
            injectMethod.invoke(inputManager, ev, INJECT_INPUT_EVENT_MODE_ASYNC);
        } catch (Exception e) {
            System.err.println("[InputInjector] injectKey failed: " + e.getMessage());
        }
    }

    private synchronized void releaseAllPointers() {
        for (int id = 0; id < MAX_POINTERS; id++) {
            if (active[id]) {
                handleTouch(ACTION_UP, id, pointerX[id] / Math.max(1, screenWidth), pointerY[id] / Math.max(1, screenHeight));
            }
        }
    }

    private int countActive() {
        int c = 0;
        for (boolean b : active) {
            if (b) c++;
        }
        return c;
    }

    private int indexOfPointer(int pointerId) {
        int idx = 0;
        for (int id = 0; id < MAX_POINTERS; id++) {
            if (!active[id]) continue;
            if (id == pointerId) return idx;
            idx++;
        }
        return 0;
    }
}
