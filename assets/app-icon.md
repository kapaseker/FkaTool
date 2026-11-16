# Application icon

The approved F + USB mark uses amber `#f2a93b` with a transparent background.
`app-icon.svg` uses a 48-unit grid; `app-icon-small.svg` adjusts the USB shell,
opening and tongue for 16–32px instead of simply shrinking the large artwork.
The 20px PNG is used by the custom title bar.

Regenerate the PNG assets and multi-size Windows ICO on Windows:

```powershell
powershell -NoProfile -STA -ExecutionPolicy Bypass -File scripts/generate-app-icon.ps1
```

The script checks transparency and silhouette coverage for each size. Review
the results on both light and dark backgrounds at their actual display size.

References: [Windows icon design](https://learn.microsoft.com/en-us/windows/apps/design/iconography/app-icon-design)
and [Windows icon construction](https://learn.microsoft.com/en-us/windows/apps/design/iconography/app-icon-construction).
The silhouette's footprint is an optical design choice, not a mandated percentage.
