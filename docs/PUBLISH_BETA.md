# Staff pre-release checklist

Run commands from the repository root. Keep the remote branch unpublished until the media review is complete. The repository was private at preparation time. Test both links in a browser signed in with a staff account that has repository access. A public pre-release is visible publicly. Use a private distribution channel for staff-only binaries if the repository is public.

## Add media

1. Copy approved PNGs into docs/media. Remove identifying information, keys, personal notifications and real project content.
2. Replace the root README's VELOCITY_MEDIA comment block with the relevant images. The image links must be outside the HTML comment.

```md
![Workspace](docs/media/workspace.png)
![Installer](docs/media/installer.png)
```

3. For a video, drag an approved MP4 into a GitHub Markdown editor that accepts attachments. Wait for upload, copy the generated URL, and place it on its own line in the local README. A link is a fallback if the page does not embed a player. The upload sends the clip to GitHub even without submitting the draft. Do not upload confidential footage. Verify playback as an authorized viewer. See [GitHub attachment guidance](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/attaching-files).

## Publish only after review

```powershell
git branch --show-current
git add -- README.md docs/media
git diff --cached --check
git diff --cached --stat
git commit -m "Prepare R&A Studio Velocity v1.0.0-beta"
git push -u origin beta/v1.0.0-beta
gh pr create --base main --head beta/v1.0.0-beta --title "R&A Studio Velocity v1.0.0-beta" --body-file docs/PR_RELEASE_NOTES_v1.0.0-beta.md
```

If GitHub CLI is unavailable, use Compare & pull request and paste the PR notes. Review CI and merge. Check that the final commit matches the tested sources. Rebuild from the approved commit if anything changed. Confirm signing status, licensing, private feedback settings and the checksum manifest. The GitHub CLI example creates a draft and assumes the approved merge is the tip of origin/main. Check the hash before running it.

```powershell
git fetch origin main
$approved = git rev-parse origin/main
git log -1 --oneline $approved
$files = @(Get-ChildItem target/RA-Studio-Velocity-1.0.0-beta-* -File | Where-Object Extension -in '.exe','.zip' | Select-Object -ExpandProperty FullName)
if ($files.Count -ne 3) { throw 'Review package inventory' }
gh release create v1.0.0-beta --draft --prerelease --target $approved --title "R&A Studio Velocity v1.0.0-beta" --notes-file docs/GITHUB_RELEASE_NOTES_v1.0.0-beta.md @files target/SHA256SUMS.txt
```

Alternatively create a GitHub draft release at the approved commit, mark it as a pre-release, paste the release notes and attach both installers, the portable archive and SHA256SUMS.txt. Verify all downloads before enabling the separate Alpha announcement. Never replace an existing tag or auto-update Alpha.
