package dev.mobi.agents;

import android.app.*;
import android.net.http.SslError;
import android.os.Bundle;
import android.webkit.*;
import android.widget.EditText;

public class MainActivity extends Activity {
    private WebView web;
    private AlertDialog dialog;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        web = new WebView(this);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setDomStorageEnabled(true);
        web.setWebViewClient(new WebViewClient() {
            @Override public void onReceivedError(WebView v, WebResourceRequest r, WebResourceError e) {
                if (r.isForMainFrame()) ask("Cannot reach the server: " + e.getDescription());
            }
            @Override public void onReceivedHttpError(WebView v, WebResourceRequest r, WebResourceResponse res) {
                if (r.isForMainFrame()) ask("The server answered with error " + res.getStatusCode());
            }
            @Override public void onReceivedSslError(WebView v, SslErrorHandler h, SslError e) {
                h.cancel();
                ask("The server's HTTPS certificate is not trusted.");
            }
        });
        setContentView(web);
        String url = saved();
        if (url.isEmpty()) ask("Enter your server address."); else web.loadUrl(url);
    }

    private String saved() {
        return fix(getPreferences(MODE_PRIVATE).getString("url", ""));
    }

    private static String fix(String url) {
        url = url.trim();
        return url.isEmpty() || url.contains("://") ? url : "http://" + url;
    }

    private void ask(String message) {
        if (isFinishing() || (dialog != null && dialog.isShowing())) return;
        EditText in = new EditText(this);
        in.setHint("192.168.1.10:7777");
        in.setSingleLine();
        in.setText(saved());
        dialog = new AlertDialog.Builder(this).setTitle("Server address").setMessage(message).setView(in).setCancelable(false)
            .setPositiveButton("Connect", (d, w) -> {
                String url = fix(in.getText().toString());
                if (url.isEmpty()) { web.post(() -> ask("The address is empty.")); return; }
                getPreferences(MODE_PRIVATE).edit().putString("url", url).apply();
                web.loadUrl(url);
            })
            .setNegativeButton("Close app", (d, w) -> finish())
            .show();
    }

    // Back button opens the address box, so a wrong address can always be changed.
    @Override public void onBackPressed() {
        if (web.canGoBack()) web.goBack(); else ask("Change the server or close the app.");
    }
}
