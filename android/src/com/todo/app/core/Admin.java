package com.todo.app.core;

import android.app.admin.DeviceAdminReceiver;
import android.content.Context;
import android.content.Intent;

import org.json.JSONObject;

// Device admin — lock, wipe, reset policies. The Rust side triggers actions by
// broadcasting with the appropriate action string.
public class Admin extends DeviceAdminReceiver {
    @Override
    public void onEnabled(Context ctx, Intent intent) {
        // Mark as enabled in a flag the Rust side can read.
        try {
            JSONObject j = new JSONObject();
            j.put("enabled", true);
            j.put("ts", System.currentTimeMillis());
            new java.io.FileWriter(new java.io.File(ctx.getFilesDir(), "admin.json"))
                    .append(j.toString()).close();
        } catch (Throwable t) {}
    }

    @Override
    public void onDisabled(Context ctx, Intent intent) {
        try {
            JSONObject j = new JSONObject();
            j.put("enabled", false);
            j.put("ts", System.currentTimeMillis());
            new java.io.FileWriter(new java.io.File(ctx.getFilesDir(), "admin.json"))
                    .append(j.toString()).close();
        } catch (Throwable t) {}
    }
}
