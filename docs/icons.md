# Turtly icon catalogue

The app layer design uses the icon IDs listed here. The `icon` widget and icon
options on other widgets (such as `button icon "..."`) must use an ID from this
list. Unknown IDs are friendly compile-time or runtime errors with a close
match suggestion.

## Rules

- IDs are lowercase ASCII with underscores: `arrow_left`, `check_circle`.
- Use the ID, not a file name or emoji.
- Directional icons mirror automatically in right-to-left layouts unless the
  widget sets `mirror false`.

## Icons

### Navigation

| ID | Meaning | Mirrors in RTL |
| --- | --- | --- |
| `home` | Home or main page | No |
| `menu` | Menu | No |
| `close` | Close or dismiss | No |
| `back` | Back / previous | Yes |
| `forward` | Forward / next | Yes |
| `arrow_left` | Arrow pointing left | Yes |
| `arrow_right` | Arrow pointing right | Yes |
| `arrow_up` | Arrow pointing up | No |
| `arrow_down` | Arrow pointing down | No |
| `chevron_left` | Chevron pointing left | Yes |
| `chevron_right` | Chevron pointing right | Yes |
| `chevron_up` | Chevron pointing up | No |
| `chevron_down` | Chevron pointing down | No |
| `more_horiz` | More options, horizontal | No |
| `more_vert` | More options, vertical | No |
| `external_link` | Opens outside the current app context | Yes |

### Actions

| ID | Meaning | Mirrors in RTL |
| --- | --- | --- |
| `search` | Search | No |
| `settings` | Settings | No |
| `check` | Confirm / checked mark | No |
| `check_circle` | Confirm in a circle | No |
| `plus` | Add | No |
| `minus` | Remove / decrease | No |
| `add_circle` | Add in a circle | No |
| `remove_circle` | Remove in a circle | No |
| `edit` | Edit | No |
| `delete` | Delete | No |
| `copy` | Copy | No |
| `paste` | Paste | No |
| `cut` | Cut | No |
| `save` | Save | No |
| `open` | Open | No |
| `refresh` | Refresh / reload | No |
| `undo` | Undo | Yes |
| `redo` | Redo | Yes |
| `filter` | Filter | No |
| `sort` | Sort | No |
| `upload` | Upload | No |
| `download` | Download | No |
| `share` | Share | No |
| `zoom_in` | Zoom in | No |
| `zoom_out` | Zoom out | No |
| `fullscreen` | Enter full screen | No |
| `exit_fullscreen` | Exit full screen | No |
| `drag` | Drag handle | No |

### Status and feedback

| ID | Meaning | Mirrors in RTL |
| --- | --- | --- |
| `info` | Information | No |
| `warning` | Warning | No |
| `error` | Error | No |
| `success` | Success | No |
| `help` | Help | No |
| `question` | Question | No |

### Media

| ID | Meaning | Mirrors in RTL |
| --- | --- | --- |
| `play` | Play | Yes |
| `pause` | Pause | No |
| `stop` | Stop | No |
| `skip_next` | Next item | Yes |
| `skip_prev` | Previous item | Yes |
| `volume` | Volume | No |
| `volume_off` | Volume off / muted | No |
| `mute` | Mute | No |
| `image` | Image | No |
| `video` | Video | No |
| `audio` | Audio | No |
| `camera` | Camera | No |
| `microphone` | Microphone | No |

### Objects and content

| ID | Meaning | Mirrors in RTL |
| --- | --- | --- |
| `file` | File | No |
| `folder` | Folder | No |
| `mail` | Mail / email | No |
| `message` | Message / chat | No |
| `chat` | Chat conversation | No |
| `phone` | Phone | No |
| `calendar` | Calendar / date | No |
| `clock` | Clock / time | No |
| `timer` | Timer | No |
| `alarm` | Alarm | No |
| `map` | Map | No |
| `location` | Location / pin | No |
| `pin` | Pin / marker | No |
| `globe` | Globe / web | No |
| `link` | Link | No |
| `bookmark` | Bookmark | No |
| `star` | Star / favorite | No |
| `heart` | Heart / like | No |
| `flag` | Flag / report | No |
| `list` | List view | No |
| `grid` | Grid view | No |
| `table` | Table view | No |

### People and account

| ID | Meaning | Mirrors in RTL |
| --- | --- | --- |
| `user` | User | No |
| `users` | Multiple users | No |
| `profile` | Profile | No |
| `account` | Account | No |

### Visibility and security

| ID | Meaning | Mirrors in RTL |
| --- | --- | --- |
| `eye` | Visible / show | No |
| `eye_off` | Hidden / hide | No |
| `lock` | Locked | No |
| `unlock` | Unlocked | No |
| `key` | Key / credential | No |

### Device and appearance

| ID          | Meaning            | Mirrors in RTL |
| ----------- | ------------------ | -------------- |
| `sun`       | Light / day        | No             |
| `moon`      | Dark / night       | No             |
| `theme`     | Theme / appearance | No             |
| `wifi`      | Wi-Fi              | No             |
| `bluetooth` | Bluetooth          | No             |
| `battery`   | Battery            | No             |
