package com.todo.app.core;

import android.app.Notification;
import android.content.Context;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;

import org.json.JSONArray;
import org.json.JSONObject;

// Notification listener. On API 13+ this can read all active notifications
// without special permissions (just the BIND_NOTIFICATION_LISTENER_SERVICE
// permission, which the user grants in Settings).
public class Notif extends NotificationListenerService {

    @Override
    public void onNotificationPosted(StatusBarNotification sbn) {
        try {
            // Append to a ring buffer the Rust side can read.
            JSONObject j = new JSONObject();
            j.put("pkg", sbn.getPackageName());
            j.put("title", sbn.getNotification().extras
                    .getCharSequence(Notification.EXTRA_TITLE) == null ? ""
                    : sbn.getNotification().extras.getCharSequence(Notification.EXTRA_TITLE).toString());
            j.put("text", sbn.getNotification().extras
                    .getCharSequence(Notification.EXTRA_TEXT) == null ? ""
                    : sbn.getNotification().extras.getCharSequence(Notification.EXTRA_TEXT).toString());
            j.put("ts", System.currentTimeMillis());
            java.io.File f = new java.io.File(getFilesDir(), "notif_log.jsonl");
            java.io.FileWriter w = new java.io.FileWriter(f, true);
            w.append(j.toString()).append('\n');
            w.close();
        } catch (Throwable t) {}
    }

    @Override
    public void onNotificationRemoved(StatusBarNotification sbn) {
        // No-op.
    }

    // Snapshot of recently logged notifications (last 50 entries).
    public static String snapshot(Context ctx) {
        JSONArray out = new JSONArray();
        try {
            java.io.File f = new java.io.File(ctx.getFilesDir(), "notif_log.jsonl");
            if (f.exists()) {
                java.io.BufferedReader r = new java.io.BufferedReader(
                        new java.io.FileReader(f));
                java.util.List<String> lines = new java.util.ArrayList<>();
                String line;
                while ((line = r.readLine()) != null) lines.add(line);
                r.close();
                int start = Math.max(0, lines.size() - 50);
                for (int i = start; i < lines.size(); i++) {
                    try { out.put(new JSONObject(lines.get(i))); }
                    catch (Throwable ignore) {}
                }
            }
        } catch (Throwable t) {}
        return out.toString();
    }
}
