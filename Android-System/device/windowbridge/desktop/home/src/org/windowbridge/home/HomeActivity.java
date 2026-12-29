package org.windowbridge.home;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.LauncherActivityInfo;
import android.content.pm.LauncherApps;
import android.os.Bundle;
import android.os.Process;
import android.provider.Settings;
import android.view.Gravity;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.EditText;
import android.text.Editable;
import android.text.TextWatcher;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

public final class HomeActivity extends Activity {
    private LinearLayout apps;
    private EditText search;
    private boolean nativeReady;
    private static native boolean nativeMatches(String label, String query);

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        try { System.loadLibrary("windowbridge_guest"); nativeReady = true; }
        catch (UnsatisfiedLinkError ignored) { nativeReady = false; }
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(24, 24, 24, 24);
        TextView title = new TextView(this);
        title.setText(R.string.apps);
        title.setTextSize(24);
        root.addView(title);
        LinearLayout actions = new LinearLayout(this);
        Button settings = new Button(this);
        settings.setText(R.string.settings);
        settings.setOnClickListener(v -> startActivity(new Intent(Settings.ACTION_SETTINGS)));
        actions.addView(settings);
        Button browser = new Button(this);
        browser.setText(R.string.browser);
        browser.setOnClickListener(v -> startActivity(new Intent(this, BrowserActivity.class)));
        actions.addView(browser);
        root.addView(actions);
        search = new EditText(this);
        search.setSingleLine(true);
        search.setHint(R.string.apps);
        root.addView(search);
        search.addTextChangedListener(new TextWatcher() {
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            public void onTextChanged(CharSequence s, int start, int before, int count) { populate(); }
            public void afterTextChanged(Editable e) {}
        });
        ScrollView scroll = new ScrollView(this);
        apps = new LinearLayout(this);
        apps.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(apps);
        root.addView(scroll);
        setContentView(root);
    }
    @Override protected void onResume() {
        super.onResume();
        populate();
    }
    private void populate() {
        if (apps == null || search == null) return;
        apps.removeAllViews();
        String query = search.getText().toString();
        LauncherApps launcher = getSystemService(LauncherApps.class);
        if (launcher == null) return;
        List<LauncherActivityInfo> entries = new ArrayList<>(
            launcher.getActivityList(null, Process.myUserHandle()));
        entries.sort(Comparator.comparing(a -> a.getLabel().toString(), String.CASE_INSENSITIVE_ORDER));
        for (LauncherActivityInfo entry : entries) {
            String label = entry.getLabel().toString();
            boolean matches = nativeReady ? nativeMatches(label, query)
                : label.toLowerCase(java.util.Locale.ROOT).contains(query.trim().toLowerCase(java.util.Locale.ROOT));
            if (!matches) continue;
            Button button = new Button(this);
            button.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
            button.setText(entry.getLabel());
            button.setCompoundDrawablesWithIntrinsicBounds(entry.getBadgedIcon(0), null, null, null);
            button.setOnClickListener(v -> launcher.startMainActivity(
                entry.getComponentName(), entry.getUser(), null, null));
            apps.addView(button);
        }
    }
}
