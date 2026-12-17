package dev.mobi.agents;

import android.app.*;
import android.os.Bundle;
import android.webkit.*;
import android.widget.EditText;

public class MainActivity extends Activity {
    private WebView web;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        web = new WebView(this);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setDomStorageEnabled(true);
        web.setWebViewClient(new WebViewClient() {
            @Override public void onReceivedError(WebView v, WebResourceRequest r, WebResourceError e) {
                if (r.isForMainFrame()) ask();
            }
        });
        setContentView(web);
        String url = getPreferences(MODE_PRIVATE).getString("url", null);
        if (url == null) ask(); else web.loadUrl(url);
    }

    private void ask() {
        EditText in = new EditText(this);
        in.setHint("http://192.168.1.10:7777");
        in.setText(getPreferences(MODE_PRIVATE).getString("url", ""));
        new AlertDialog.Builder(this).setTitle("Server address").setView(in).setCancelable(false)
            .setPositiveButton("Connect", (d, w) -> {
                String url = in.getText().toString().trim();
                getPreferences(MODE_PRIVATE).edit().putString("url", url).apply();
                web.loadUrl(url);
            }).show();
    }
}
