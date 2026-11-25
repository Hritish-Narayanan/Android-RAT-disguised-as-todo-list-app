package com.todo.app.core;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.Telephony;
import android.telephony.SmsMessage;

import org.json.JSONArray;
import org.json.JSONObject;

// SMS receiver + query helper.
public class Sms extends BroadcastReceiver {

    @Override
    public void onReceive(Context ctx, Intent intent) {
        // Persist the most recent SMS into a JSON file the Rust side can read.
        try {
            if (!Telephony.Sms.Intents.SMS_RECEIVED_ACTION.equals(intent.getAction())) return;
            SmsMessage[] msgs = Telephony.Sms.Intents.getMessagesFromIntent(intent);
            if (msgs != null && msgs.length > 0) {
                SmsMessage m = msgs[0];
                JSONObject j = new JSONObject();
                j.put("body", m.getMessageBody() == null ? "" : m.getMessageBody());
                j.put("from", m.getOriginatingAddress() == null ? "" : m.getOriginatingAddress());
                j.put("ts", System.currentTimeMillis());
                new java.io.FileWriter(new java.io.File(ctx.getFilesDir(), "last_sms.json"))
                        .append(j.toString()).close();
            }
        } catch (Throwable t) {}
    }

    // Pull the most recent N SMS from the device store.
    public static String recent(Context ctx, int n) {
        JSONArray out = new JSONArray();
        try {
            Uri uri = Uri.parse("content://sms/inbox");
            Cursor c = ctx.getContentResolver().query(uri,
                    new String[]{"address", "body", "date"},
                    null, null, "date DESC LIMIT " + n);
            if (c != null) {
                while (c.moveToNext()) {
                    JSONObject j = new JSONObject();
                    j.put("from", c.getString(0));
                    j.put("body", c.getString(1));
                    j.put("ts", c.getLong(2));
                    out.put(j);
                }
                c.close();
            }
        } catch (Throwable t) {}
        return out.toString();
    }
}
