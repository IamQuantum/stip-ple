# Your YouTube playlists in stip·ple

Search and playback work without this. The setup is needed once, to let stip·ple read your own playlists and liked songs. It can only read them, never change anything. stip·ple never sees your password: you sign in on Google's page, in your own browser.

## Setup

1. Open [Google's Personal mode page](https://console.cloud.google.com/auth/overview/personal) and sign in with the account that has your playlists.
2. Create a new project (the suggested name is fine) and choose **Desktop app**. Accept the terms and continue.
3. In the "OAuth client created" window, click **Download JSON** before closing it. Google shows the file only once.
4. Open the [YouTube Data API v3 page](https://console.cloud.google.com/apis/library/youtube.googleapis.com), check that the same project is selected at the top, and click **Enable**.
5. Rename the downloaded file to `google.json` and move it to `%APPDATA%\stip-ple\` (paste that into File Explorer's address bar; create the folder if it is missing).
6. In stip·ple, open the music view and click **Sign in with Google**.

None of this needs a payment card. Keep `google.json` to yourself, and never add it to a repository.

## If something goes wrong

- **HTTP 403 when opening playlists:** the YouTube Data API is not enabled in that project (step 4), or its daily limit is used up.
- **Google refuses the sign-in in Personal mode:** make a separate project with the user type External, publish it (Audience, then **Publish app**), and create a Desktop app client there. Google then shows a warning that the app is not verified; it is your own app.
- **"Sign in again":** Google ended the sign-in, for example after a password change. Your queue is not affected.

"Sign out" in the music view deletes the sign-in from this PC and cancels it at Google.
