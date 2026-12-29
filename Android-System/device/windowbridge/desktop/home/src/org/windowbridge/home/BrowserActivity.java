package org.windowbridge.home;

import android.app.Activity;
import android.net.Uri;
import android.os.Bundle;
import android.view.inputmethod.EditorInfo;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;

public final class BrowserActivity extends Activity {
    private WebView web;
    private EditText address;
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        LinearLayout bar = new LinearLayout(this);
        address = new EditText(this);
        address.setSingleLine(true);
        address.setHint(R.string.address);
        address.setImeOptions(EditorInfo.IME_ACTION_GO);
        bar.addView(address, new LinearLayout.LayoutParams(0, -2, 1));
        Button go = new Button(this);
        go.setText(R.string.go);
        go.setOnClickListener(v -> navigate(address.getText().toString()));
        address.setOnEditorActionListener((v, action, event) -> {
            if (action == EditorInfo.IME_ACTION_GO) {
                navigate(address.getText().toString());
                return true;
            }
            return false;
        });
        bar.addView(go);
        root.addView(bar);
        web = new WebView(this);
        web.setWebViewClient(new WebViewClient());
        root.addView(web, new LinearLayout.LayoutParams(-1, 0, 1));
        setContentView(root);
        if (getIntent().getDataString() != null) navigate(getIntent().getDataString());
    }
    private void navigate(String raw) {
        String value = raw.trim();
        if (value.isEmpty()) return;
        if (!value.contains("://")) value = "https://" + value;
        Uri uri = Uri.parse(value);
        if (("https".equalsIgnoreCase(uri.getScheme()) || "http".equalsIgnoreCase(uri.getScheme()))
                && uri.getHost() != null) {
            address.setText(value);
            web.loadUrl(value);
        }
    }
    @Override public void onDestroy() {
        if (web != null) web.destroy();
        super.onDestroy();
    }
}
