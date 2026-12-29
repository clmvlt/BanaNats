
## UPDATE


### URL
```
GET /api/about
```


### RESPONSE
```typescript
{
    current_version: string;
    latest_version: string;
    should_update: boolean;
    can_install: boolean;     // false in a browser: use the releases page
}
```


## INSTALL

Desktop app on Windows only. Downloads the latest release, checks its SHA-256, then closes the app and starts the new version.


### URL
```
POST /api/update
```


### RESPONSE
`200` with no content, `403` where updates are not available, `409` when one is already running, `500` when it fails: the app is then left as it was.
