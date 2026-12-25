package app.hyperpray;

import android.content.Context;
import org.json.JSONException;
import org.json.JSONObject;

/** The Rust core: every time, date and plan comes from here. */
final class Core {
    static final String TAG = "HyperPray";

    static {
        System.loadLibrary("hyperpray");
    }

    private Core() {}

    private static native String ask(String question);

    /**
     * Where the settings are kept: storage that can be read before the phone
     * is first unlocked, so that the adhan also sounds after a restart at
     * night. It holds no secrets.
     */
    static Context early(Context context) {
        return context.isDeviceProtectedStorage()
                ? context
                : context.createDeviceProtectedStorageContext();
    }

    private static JSONObject send(Context context, JSONObject question) throws JSONException {
        question.put("dir", early(context).getFilesDir().getPath());
        JSONObject answer = new JSONObject(ask(question.toString()));
        if (answer.has("error")) {
            throw new JSONException(answer.getString("error"));
        }
        return answer;
    }

    static JSONObject plan(Context context) throws JSONException {
        return send(context, new JSONObject()
                .put("ask", "plan").put("now", System.currentTimeMillis()));
    }

    static JSONObject home(Context context) throws JSONException {
        return send(context, new JSONObject()
                .put("ask", "home").put("now", System.currentTimeMillis()));
    }

    static JSONObject bar(Context context) throws JSONException {
        return send(context, new JSONObject()
                .put("ask", "bar").put("now", System.currentTimeMillis()));
    }

    /** Whether the app may stop for a moment now. */
    static boolean calm(Context context) throws JSONException {
        return send(context, new JSONObject()
                .put("ask", "calm").put("now", System.currentTimeMillis())).getBoolean("calm");
    }

    /** The newer version's file in GitHub's answer; null when there is none. */
    static JSONObject release(Context context, String reply, String end) throws JSONException {
        return send(context, new JSONObject()
                .put("ask", "release").put("reply", reply).put("end", end)).optJSONObject("file");
    }

    static JSONObject settings(Context context) throws JSONException {
        return send(context, new JSONObject().put("ask", "settings"));
    }
}
