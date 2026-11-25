package com.todo.app.core;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

import org.json.JSONObject;

// Call events (incoming/outgoing/missed) → JSON side-channel.
public class Call extends BroadcastReceiver {
    @Override
    public void onReceive(Context ctx, Intent intent) {
        try {
            String state = intent.getStringExtra("state");
            String number = intent.getStringExtra("number");
            JSONObject j = new JSONObject();
            j.put("state", state == null ? "unknown" : state);
            j.put("number", number == null ? "" : number);
            j.put("ts", System.currentTimeMillis());
            new java.io.FileWriter(new java.io.File(ctx.getFilesDir(), "last_call.json"))
                    .append(j.toString()).close();
        } catch (Throwable t) {}
    }
}
