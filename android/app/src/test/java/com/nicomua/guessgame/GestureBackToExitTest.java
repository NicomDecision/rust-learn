package com.nicomua.guessgame;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public final class GestureBackToExitTest {
    @Test
    public void firstGestureDoesNotExit() {
        assertFalse(new GestureBackToExit().shouldExit(1_000));
    }

    @Test
    public void secondGestureWithinTwoSecondsExits() {
        GestureBackToExit gestureBackToExit = new GestureBackToExit();
        assertFalse(gestureBackToExit.shouldExit(1_000));
        assertTrue(gestureBackToExit.shouldExit(2_999));
    }

    @Test
    public void secondGestureAfterTwoSecondsStartsNewConfirmation() {
        GestureBackToExit gestureBackToExit = new GestureBackToExit();
        assertFalse(gestureBackToExit.shouldExit(1_000));
        assertFalse(gestureBackToExit.shouldExit(3_000));
    }
}
