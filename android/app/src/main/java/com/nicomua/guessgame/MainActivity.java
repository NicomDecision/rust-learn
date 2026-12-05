package com.nicomua.guessgame;

import android.app.NativeActivity;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.widget.Toast;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;

public final class MainActivity extends NativeActivity {

  private final GestureBackToExit gestureBackToExit = new GestureBackToExit();
  private OnBackInvokedCallback backCallback;

  @Override
  public void onCreate(Bundle savedInstanceState) {
    super.onCreate(savedInstanceState);
    // API 33+ routes both the back gesture and the nav-bar button here.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      backCallback = this::confirmBackPress;
      getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
        OnBackInvokedDispatcher.PRIORITY_DEFAULT,
        backCallback
      );
    }
  }

  @Override
  public void onDestroy() {
    if (backCallback != null) {
      getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(
        backCallback
      );
    }
    super.onDestroy();
  }

  private void confirmBackPress() {
    if (gestureBackToExit.shouldExit(SystemClock.elapsedRealtime())) {
      finish();
    } else {
      Toast.makeText(
        this,
        "Press back again to exit",
        Toast.LENGTH_SHORT
      ).show();
    }
  }
}
