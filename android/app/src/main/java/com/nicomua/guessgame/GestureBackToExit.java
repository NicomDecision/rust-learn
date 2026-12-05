package com.nicomua.guessgame;

final class GestureBackToExit {
    private static final long CONFIRM_INTERVAL_MS = 2_000;
    private long lastBackPress = -1;

    boolean shouldExit(long now) {
        boolean shouldExit = lastBackPress >= 0 && now - lastBackPress < CONFIRM_INTERVAL_MS;
        lastBackPress = now;
        return shouldExit;
    }
}
