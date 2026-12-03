package com.nicomua.guessgame;

import android.app.NativeActivity;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.widget.Toast;
import android.window.BackEvent;
import android.window.OnBackAnimationCallback;
import android.window.OnBackInvokedDispatcher;

public final class MainActivity extends NativeActivity {
    private final GestureBackToExit gestureBackToExit = new GestureBackToExit();
    private OnBackAnimationCallback backCallback;
    private boolean backGesture;

    @Override
    public void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // shortcut: gesture-only confirmation needs API 34 touch metadata; extend if older Android exposes it.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            backCallback = new OnBackAnimationCallback() {
                @Override
                public void onBackStarted(BackEvent event) {
                    backGesture = !Float.isNaN(event.getTouchX());
                }

                @Override
                public void onBackCancelled() {
                    backGesture = false;
                }

                @Override
                public void onBackInvoked() {
                    if (backGesture) {
                        handleBackGesture();
                    } else {
                        finish();
                    }
                    backGesture = false;
                }
            };
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT, backCallback);
        }
    }

    @Override
    public void onDestroy() {
        if (backCallback != null) {
            getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(backCallback);
        }
        super.onDestroy();
    }

    private void handleBackGesture() {
        if (gestureBackToExit.shouldExit(SystemClock.elapsedRealtime())) {
            finish();
        } else {
            Toast.makeText(this, "Swipe back again to exit", Toast.LENGTH_SHORT).show();
        }
    }
}
