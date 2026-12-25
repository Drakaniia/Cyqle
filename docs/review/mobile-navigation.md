# Cyqle mobile usability audit

The review covered setup, guest sign-in, the five tracking tabs, day logging, and settings sheets. I used a local test profile with no personal records.

| Priority | Finding | Change |
| --- | --- | --- |
| High | Android Back could leave the app while a sheet or another tab was open. | The current screen handles Back first. In tracking, Back closes the sheet, retraces tab visits, and returns to the launcher at the root. |
| High | On Android 15 with WebView 124, system buttons covered part of Get started. | The Android activity reserves the system bars and cutout before laying out the WebView. |
| High | Switching tabs discarded an unfinished log and reset scroll positions. | Visited tabs stay mounted for the tracking session. Switching tabs preserves the current draft. Leaving Log or Calendar resets the clear or delete confirmation. |
| Medium | The selected icon shrank to 72% and sprang back. | A floating bar slides the selection highlight between five fixed-size icons. The active tab shows its name. Every tab has an accessible name. |
| Medium | Switching screens had no directional cue. | Taps and Back move panels in tab order. Horizontal drags reveal the adjacent panel. Reduced motion skips the slide. |
| Medium | A fast horizontal swipe could consume the next tap. | The pager cancels native fling behavior only after recognizing a horizontal drag. It ignores the outer 24 CSS pixels, text fields and multi-touch. |
| Medium | The month following December showed an empty January grid. | Month comparison uses the normalized date. The test checks all 62 days across the year boundary. |

## Verification

The Android 15 emulator passed the sequence in three-button mode, after switching to gestures, and after switching back. Android recreated the activity on each switch. The same process resumed after leaving Cycle in all three runs. Opening a log from a selected calendar day and pressing Back restored that day.

Earlier builds produced a focus timeout during a cold launch and a native graphics crash during shutdown. Neither recurred in the final three runs. The activity now sends the root task to the background. A cold launch on a physical phone still needs verification.

Run `pnpm --filter mobile exec playwright install chromium` once if Chromium is missing. Run `pnpm --filter mobile test:navigation` to build the UI and test it with synthetic data. The tests cover 320, 360, and 412 CSS pixel widths, Android events, browser Back, dark mode, RTL, reduced motion, sign-in, setup, swipes, and log drafts.

On Android, use both three-button and gesture navigation. From Cycle, tap Calendar, swipe to Log, tap Profile, and open Life stage. Back should close Life stage, then visit Log, Calendar, and Cycle, in that order. One more Back should show the launcher. Reopen Cyqle and check that the navigation bar clears the system controls. Switch Android navigation modes while Cyqle is running and repeat the test to catch lost Back handlers after activity recreation.

## Limits

The test device was an Android 15 x86_64 emulator. Physical phones, iOS, live account sign-in, and screen reader output remain unverified. Draft retention covers tab changes in the same session. Changing the log date, signing out, locking the app, or process termination can still discard unsaved input.
