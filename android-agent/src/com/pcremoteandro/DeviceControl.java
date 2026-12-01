package com.pcremoteandro;

import android.os.Build;
import android.os.IBinder;

import java.lang.reflect.Method;

/**
 * Controls physical screen power state so the phone display can be turned off
 * while mirroring to reduce heat and battery drain.
 */
public class DeviceControl {
    private static final int POWER_MODE_OFF = 0;
    private static final int POWER_MODE_NORMAL = 2;

    public static void setScreenPower(boolean on) {
        try {
            Class<?> scClass = Class.forName("android.view.SurfaceControl");
            IBinder token = getBuiltInDisplayToken(scClass);
            if (token == null) return;
            Method setPower = scClass.getDeclaredMethod("setDisplayPowerMode", IBinder.class, int.class);
            setPower.invoke(null, token, on ? POWER_MODE_NORMAL : POWER_MODE_OFF);
        } catch (Exception e) {
            System.err.println("[DeviceControl] setScreenPower failed: " + e.getMessage());
        }
    }

    private static IBinder getBuiltInDisplayToken(Class<?> scClass) {
        try {
            if (Build.VERSION.SDK_INT >= 34) {
                Class<?> dmClass = Class.forName("com.android.server.display.DisplayControl");
                Method getIds = dmClass.getDeclaredMethod("getPhysicalDisplayIds");
                long[] ids = (long[]) getIds.invoke(null);
                if (ids != null && ids.length > 0) {
                    Method getToken = dmClass.getDeclaredMethod("getPhysicalDisplayToken", long.class);
                    return (IBinder) getToken.invoke(null, ids[0]);
                }
            } else if (Build.VERSION.SDK_INT >= 29) {
                Method getInternal = scClass.getDeclaredMethod("getInternalDisplayToken");
                return (IBinder) getInternal.invoke(null);
            }
        } catch (Exception ignored) {
        }
        return null;
    }
}
