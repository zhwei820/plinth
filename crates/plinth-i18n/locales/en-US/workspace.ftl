## Common

workspace-open-folder-first = Open a folder first
workspace-no-open-file = No file is open
workspace-list-separator = { ", " }
workspace-quoted-name = “{ $name }”

## File tree and sidebar

workspace-tree-expand-limit = Too many folders. Only the first { $count } were expanded.
workspace-tree-invalid-name = Invalid name
workspace-tree-name-taken = An item with this name already exists
workspace-tree-cannot-rename = This item can’t be renamed
workspace-tree-cannot-move = This item can’t be moved
workspace-tree-move-into-itself = Can’t move an item into itself
workspace-tree-name-taken-in = “{ $folder }” already contains an item with this name
workspace-tree-target-outside = The destination isn’t in the current folder
workspace-tree-copy-into-itself = Can’t copy an item into itself
workspace-tree-cannot-copy = This item can’t be copied
workspace-tree-tool-new-file = New file
workspace-tree-tool-new-folder = New folder
workspace-tree-tool-refresh = Refresh
workspace-tree-tool-collapse-all = Collapse all folders
workspace-tree-tool-locate = Reveal active file
workspace-sidebar-files = Files
workspace-sidebar-search = Search
workspace-outline-title = Outline
workspace-outline-tool-expand-all = Expand All
workspace-outline-tool-collapse-all = Collapse All
workspace-outline-off = The outline is turned off in Settings
workspace-outline-no-file = Open a file to see its outline
workspace-outline-unsupported = The current tab has no outline
workspace-outline-too-large = The file is too large to show an outline
workspace-outline-reading = Reading the table of contents…
workspace-outline-no-bookmarks = This PDF has no bookmarks
workspace-outline-no-contents = This book has no table of contents
workspace-outline-no-symbols = No symbols found in this file
workspace-sidebar-no-folder = No Folder Open
workspace-tree-open-hint-key = { $key } to open a file or folder
workspace-tree-open-hint = Open a file or folder
workspace-tree-open-folder-hint-key = { $key } to open a folder
workspace-tree-open-folder-hint = Open a folder
workspace-tree-empty = This folder is empty
workspace-tree-empty-hint = Double-click here to create a file
workspace-tree-rename-file-title = Rename File
workspace-tree-rename-folder-title = Rename Folder
workspace-tree-rename-label = Name
workspace-tree-rename-placeholder = New name
workspace-tree-rename-button = Rename
workspace-unlock-title = Open Encrypted File
workspace-unlock-new-title = Set Password
workspace-unlock-file = File
workspace-unlock-password = Password
workspace-unlock-repeat = Confirm
workspace-unlock-confirm = Open
workspace-unlock-button = Enter Password
workspace-unlock-mismatch = The passwords don’t match
workspace-tree-create-placeholder = Name (use / to create subfolders)
workspace-tree-copy-failed = Couldn’t copy “{ $name }”: { $error }
workspace-tree-copying-file = Copying “{ $name }”… { $done } of { $total }
workspace-tree-copying-folder = Copying “{ $name }”… { $done } copied
workspace-tree-copy-canceled = Copy canceled
workspace-tree-move-confirm-one = Move “{ $name }” to “{ $folder }”?
workspace-tree-move-confirm-many = { $count ->
        [one] Move { $count } item to “{ $folder }”?
       *[other] Move { $count } items to “{ $folder }”?
    }
workspace-tree-move = Move
workspace-tree-dont-ask = Don’t ask again
workspace-tree-move-failed = Couldn’t move “{ $name }”: { $error }
workspace-tree-relink-failed = Couldn’t update image paths in “{ $name }”: { $error }
workspace-tree-drag-items = { $count ->
        [one] { $count } item
       *[other] { $count } items
    }
workspace-tree-drag-copy = Copy { $name }

## Open folder

workspace-open-folder-where = Where do you want to open “{ $name }”?
workspace-open-folder-where-detail = Opening it in this window closes “{ $current }” and its tabs and terminals.
workspace-open-folder-this-window = This Window
workspace-open-folder-new-window = New Window

## Start page

workspace-start-settings = Settings
workspace-start-new-file = New Note
properties-title = Properties
properties-date-display = { $year }-{ $month }-{ $day }
properties-calendar-month = { $year }-{ $month }
properties-weekdays = Su|Mo|Tu|We|Th|Fr|Sa
properties-today = Today
properties-clear = Clear
properties-invalid-value = This value does not match the property type
properties-choice-placeholder = Find or create an option…
properties-choice-caption = Select or create an option
properties-choice-empty = Type a name to create the first option
properties-choice-create = ＋  Create “{ $name }”
properties-add = Add property
properties-edit = Edit property
properties-name = Name
properties-name-placeholder = e.g. Author
properties-type = Type
properties-value = Value
properties-options = Options
properties-apply = Apply
properties-text = Text
properties-number = Number
properties-checkbox = Checkbox
properties-boolean = Boolean
properties-date = Date
properties-url = URL
properties-link = Link
properties-list = Text list
properties-array = Array
properties-object = Object
properties-null = Null
properties-add-item = Add item
properties-source-done = Done
properties-source-cancel = Cancel
properties-convert-to = Convert to
properties-reset-to = Reset to
properties-inline-flow = Inline flow
properties-insert-above = Insert above
properties-insert-below = Insert below
properties-select = Select
properties-multi-select = Multi-select
properties-check = Check
properties-uncheck = Uncheck
properties-unsupported-value = Complex YAML (preserved)
properties-item-placeholder = Add an item
properties-remove-item = Remove item
properties-delete-field = Delete property
properties-view-source = YAML source
properties-tab-fields = Fields
properties-tab-yaml = YAML
properties-empty-value = Empty
properties-invalid-yaml = Enter valid YAML properties before leaving the editor.
properties-cannot-edit = This change cannot be safely applied to the existing YAML.
properties-move-up = Move up
properties-move-down = Move down
properties-toggle-list-style = Switch list style (inline / block)
properties-list-to-block = Switch to block list
properties-list-to-inline = Switch to inline list
properties-reset-warning = Current value cannot be converted losslessly and will be reset on apply.

workspace-library-home = Home
workspace-notebook-search = Search
workspace-note-links-loading = Loading note links…
workspace-note-link-choose = Choose a note for this link…
workspace-notebook-outline-open = Open a note to see its outline
workspace-notebook-outline-empty = This note has no headings yet
workspace-notebook-search-placeholder = Search note titles or contents…
workspace-notebook-titles-only = Titles only
workspace-notebook-search-results = Search results
workspace-notebook-search-empty = No matching notes
workspace-notebook-search-keys = ↑ ↓  Select      ↵  Open      Esc  Close
workspace-notebook-search-limited = Some content was skipped in long notes or large libraries
workspace-library-notes = My Documents
workspace-add-notebook = Open Folder…
workspace-open-in-typora = Open in Typora
workspace-work-directory = Working Directory
workspace-show-in-finder = Show in Finder
workspace-open-with = Open With
workspace-file-sync = File Sync
workspace-icloud-online-only = In iCloud only. Downloads when opened.
workspace-icloud-downloading = Downloading from iCloud
workspace-icloud-uploading = Uploading to iCloud
workspace-icloud-error = iCloud sync needs attention
workspace-open-in-typora-failed = Could not open in Typora: { $error }
workspace-library-folder = Folder
workspace-library-count =
    { $count ->
        [1] 1 item
       *[other] { $count } items
    }
workspace-library-blank = Blank note
workspace-library-create-failed = Could not create the note: { $error }
workspace-library-loading = Loading folder…
workspace-library-empty = This folder is empty.
workspace-library-failed = Could not read folder: { $error }
workspace-start-open = Open File or Folder
workspace-start-open-file = Open File
workspace-start-open-folder = Open Folder
workspace-start-version = Version { $version }
workspace-start-section-start = Start
workspace-start-section-recent = Recent

## Global search

workspace-search-placeholder = Search
workspace-search-replace-placeholder = Replace
workspace-search-include = Include
workspace-search-include-example = e.g. src, *.rs
workspace-search-exclude = Exclude
workspace-search-include-ignored = Search Ignored Files (excluded by .gitignore and similar rules)
workspace-search-exclude-example = e.g. *.min.js, docs
workspace-search-searching = Searching…
workspace-search-summary = { $total ->
        [one] { $total }{ $more } result
       *[other] { $total }{ $more } results
    } in { $files ->
        [one] { $files } file
       *[other] { $files } files
    }
workspace-search-summary-searching = { $total ->
        [one] { $total }{ $more } result
       *[other] { $total }{ $more } results
    } in { $files ->
        [one] { $files } file
       *[other] { $files } files
    }, searching…
workspace-search-no-results = No results found
workspace-search-no-results-hint = Try different keywords, or adjust the match options and filters
workspace-search-no-results-hint-ignored = Try other keywords or match options. Ignored files aren’t searched; turn them on next to Exclude.
workspace-search-not-utf8 = Not UTF-8 encoded; can’t replace
workspace-search-tool-refresh = Search again
workspace-search-tool-clear = Clear search results
workspace-search-tool-expand-all = Expand all
workspace-search-tool-collapse-all = Collapse all
workspace-search-hide-filters = Hide filters
workspace-search-filter-files = Filter files
workspace-search-row-replace-all = Replace all
workspace-search-row-replace = Replace
workspace-search-row-dismiss = Remove from results
workspace-search-regex-error = Invalid regular expression: { $error }
workspace-search-include-error = Invalid include pattern: { $error }
workspace-search-exclude-error = Invalid exclude pattern: { $error }
workspace-search-line-copied = Line copied

## Global replace

workspace-replace-all-busy = The previous Replace All hasn’t finished; try again later
workspace-replace-all-searching = The search hasn’t finished; try Replace All again later
workspace-replace-all-too-many = More than { $max } results; narrow the search before replacing all
workspace-replace-all-nothing = No results to replace
workspace-replace-all-confirm-delete = Delete { $total ->
        [one] { $total } match
       *[other] { $total } matches
    } in { $files ->
        [one] { $files } file
       *[other] { $files } files
    }?
workspace-replace-all-confirm = Replace { $total ->
        [one] { $total } match
       *[other] { $total } matches
    } in { $files ->
        [one] { $files } file
       *[other] { $files } files
    } with “{ $replacement }”?
workspace-replace-all-button = Replace
workspace-replace-all-warning = Files that aren’t open will be modified directly. This can’t be undone.
workspace-replace-all-changed = The search results have changed; run Replace All again
workspace-replace-all-done = Replaced { $count ->
        [one] { $count } occurrence
       *[other] { $count } occurrences
    } in { $files ->
        [one] { $files } file
       *[other] { $files } files
    }
workspace-replace-all-unsaved = , { $opened } of them open and not yet saved
workspace-replace-all-stale = { $stale ->
        [one] ; { $stale } changed after the search and wasn’t replaced
       *[other] ; { $stale } changed after the search and weren’t replaced
    }
workspace-replace-all-failed = { $count ->
        [one] ; { $count } file wasn’t replaced ({ $error })
       *[other] ; { $count } files weren’t replaced ({ $error })
    }
workspace-replace-stale = The file changed after the search and this no longer matches; search again
workspace-replace-failed = Couldn’t replace: { $error }
workspace-replace-failed-file = { $name }: { $error }

## Find bar and prompt bar

workspace-find-regex-invalid = Invalid regex
workspace-find-searching = Searching…
workspace-find-no-results = No results
workspace-find-count = { $count ->
        [one] { $count }{ $more } match
       *[other] { $count }{ $more } matches
    }
workspace-find-placeholder = Find
workspace-find-replace-placeholder = Replace
workspace-find-toggle-replace = Toggle replace
workspace-find-match-case = Match case
workspace-find-whole-word = Match whole word
workspace-find-use-regex = Use regular expression
workspace-find-previous = Previous match
workspace-find-next = Next match
workspace-find-filter-lines = Show only matching lines
workspace-find-close = Close
workspace-find-replace = Replace
workspace-find-replace-all = Replace all
workspace-goto-title = Go to Line
workspace-goto-placeholder = line:column
workspace-goto-total = { $count ->
        [one] { $count } line
       *[other] { $count } lines
    }
workspace-notice-cancel = Cancel
workspace-notice-release-notes = View Release Notes
workspace-release-notes-title = Release Notes
workspace-release-notes-missing = There are no release notes for { $version } yet. Earlier releases are shown below.
workspace-release-notes-updated = Plinth was updated to { $version }

## Quick open

workspace-picker-languages = { $count ->
        [one] { $count } language
       *[other] { $count } languages
    }
workspace-picker-commands = { $count ->
        [one] { $count } command
       *[other] { $count } commands
    }
workspace-picker-symbols = { $count ->
        [one] { $count } symbol
       *[other] { $count } symbols
    }
workspace-picker-files-matched = { $total ->
        [one] { $matched } / { $total } file
       *[other] { $matched } / { $total } files
    }
workspace-picker-files = { $count ->
        [one] { $count } file
       *[other] { $count } files
    }
workspace-picker-placeholder = Search files by name…
workspace-picker-no-folder = Open a folder first, or type > to search commands
workspace-picker-indexing = Indexing files…
workspace-picker-goto-line-column = Go to line { $line }, column { $column }
workspace-picker-goto-line = Go to line { $line }
workspace-picker-folder-empty = No files in this folder
workspace-picker-no-matching-files = No matching files. Ignored files aren’t searched.
workspace-picker-recently-opened = Recently opened
workspace-picker-no-matching-commands = No matching commands
workspace-picker-no-matching-languages = No matching languages
workspace-picker-recently-used = Recently used
workspace-picker-symbols-too-large = File too large to list symbols
workspace-picker-no-symbols = No symbols found in this file
workspace-picker-no-matching-symbols = No matching symbols
workspace-picker-folders-placeholder = Search by name or path…
workspace-picker-languages-placeholder = Select a language…
workspace-picker-folders-new-window = { $platform ->
    [macos] ⌥↩
   *[other] Alt+Enter
} Open in New Window
workspace-picker-no-recent-folders = No recently opened folders or files
workspace-picker-no-matching-folders = No matching folders or files
workspace-conflict-modified = “{ $name }” was changed by another app

## Tooltips

workspace-tip-more-actions = More actions
workspace-tip-previous-change = Previous change
workspace-tip-next-change = Next change
workspace-tip-diff-inline = Switch to inline view
workspace-tip-diff-side-by-side = Switch to side-by-side view
workspace-tip-expand-unchanged = Expand all unchanged regions
workspace-tip-collapse-unchanged = Collapse unchanged regions
workspace-tip-close-tab = Close
workspace-tip-all-tabs = Show all tabs

## Status bar

workspace-status-spaces = Spaces: { $size }
workspace-status-update = Update
workspace-status-update-restart = Restart
workspace-status-update-retry = Retry
workspace-status-update-pacman = Run sudo pacman -Syu to update Plinth
workspace-status-update-scoop = Run scoop update plinth to update Plinth
workspace-status-not-shown = Not shown: { $features }
workspace-status-position-selected = { $position } ({ $count } selected)
workspace-status-words =
    { $count ->
        [one] { $count } word
       *[other] { $count } words
    }
workspace-status-words-selected = { $selected } / { $count } words
workspace-status-lines =
    { $count ->
        [one] { $count } line
       *[other] { $count } lines
    }
workspace-status-read-time = ~{ $minutes } min read
workspace-status-library-notes =
    { $count ->
        [one] { $count } note
       *[other] { $count } notes
    }
workspace-status-library-folders =
    { $count ->
        [one] { $count } folder
       *[other] { $count } folders
    }
workspace-status-no-document = No document open
workspace-status-selections = { $count ->
        [one] { $count } selection
       *[other] { $count } selections
    }
workspace-status-selections-chars = { $count ->
        [one] { $count } selection ({ $chars } selected)
       *[other] { $count } selections ({ $chars } selected)
    }
workspace-status-readonly = Read-Only
workspace-status-large-file = Large File
workspace-status-saving = Saving…
workspace-status-unsaved = Unsaved
workspace-status-editing = Editing
workspace-status-saved = Saved
workspace-status-sync = Sync
workspace-status-syncing = Syncing…
workspace-status-synced = Synced { $time }
workspace-status-sync-failed = Sync failed
workspace-reopen-discard = Discard Changes and Reopen
workspace-reopen-confirm = Discard changes and reopen with a different encoding?
workspace-reopen-confirm-detail = All unsaved changes will be lost.
workspace-reopen-dirty = There are unsaved changes; save or undo them before reopening
workspace-reopen-failed = Couldn’t reopen: { $error }
workspace-reopen-lossy = Some content couldn’t be decoded as { $encoding }; opened as read-only
workspace-indent-detected = Detected indentation from content: { $indent }

## Breadcrumbs

workspace-breadcrumb-read-failed = Couldn’t read: { $error }
workspace-breadcrumb-empty = Empty folder
workspace-breadcrumb-more = { $count ->
        [one] { $count } more item not shown
       *[other] { $count } more items not shown
    }
workspace-key-path-copied = Copied { $path }
workspace-key-path-none = The cursor isn’t in a JSON, YAML, or TOML key

## Compare files

workspace-compare-read-failed = Couldn’t read “{ $name }”: { $error }
workspace-compare-too-large = “{ $name }” is too large to compare
workspace-compare-binary = “{ $name }” is a binary file and can’t be compared
workspace-compare-identical = “{ $left }” and “{ $right }” are identical

## Opening and saving files

workspace-open-default-app-failed = Couldn’t open with the default app: { $error }
workspace-reveal-failed = { $action } failed: { $error }
workspace-add-folder-none = Open a folder first
workspace-add-folder-remote = Adding folders isn’t supported for remote folders yet
workspace-add-folder-overlaps = That folder is already in the window, or contains a folder that is
workspace-add-folder-failed = Couldn’t add “{ $name }”: { $error }
workspace-add-folder-skipped = These folders are no longer available and were not restored: { $names }
workspace-group-rename-title = Rename This Folder Group
workspace-group-rename-label = Name
workspace-group-rename-placeholder = Leave empty to use the folder name
workspace-group-rename-button = Rename
workspace-group-count = { $name } +{ $count }
workspace-drop-folder-ask = Add “{ $name }” as a folder, or open it?
workspace-drop-folder-ask-copy = Add “{ $name }” as a folder, or copy it into “{ $folder }”?
workspace-drop-folder-ask-detail = An added folder is listed beside the current one; opening replaces the current folder.
workspace-drop-folder-add = Add
workspace-drop-folder-open = Open
workspace-drop-folder-copy = Copy
workspace-drop-folder-copy-detail = An added folder is listed beside the current one, and nothing on disk changes.
workspace-terminal-app-fallback = Terminal
workspace-open-app-failed = Couldn’t open “{ $app }”: { $error }
workspace-deleted-on-disk-key = “{ $name }” was deleted from disk and wasn’t auto-saved; press { $key } to recreate it
workspace-watch-limit = “{ $name }” has too many folders to watch live and updates when you return to the window; raise fs.inotify.max_user_watches in the distribution
workspace-deleted-on-disk = “{ $name }” was deleted from disk and wasn’t auto-saved; save it to recreate it
workspace-save-as-dirty-elsewhere = Couldn’t save as “{ $name }”: that file has unsaved changes in another tab
workspace-save-conflict = Couldn’t save “{ $name }”: the file was changed by another app; choose which version to keep first
workspace-save-failed = Couldn’t save “{ $name }”: { $error }
workspace-save-locked = Another save is in progress in this workspace. Try saving again in a moment.
workspace-saved = Saved { $name }
workspace-drop-to-open = Drag a file or folder into the window to open it
workspace-picker-unavailable = No file chooser is available. Install xdg-desktop-portal, or drag files and folders into the window to open them
workspace-picker-failed = Couldn’t open the file chooser: { $error }
workspace-open-folder-failed = Couldn’t open folder “{ $name }”: { $error }
workspace-recent-missing = Couldn’t find “{ $path }”; removed it from the recent list
workspace-folder-missing = Couldn’t find “{ $path }”
workspace-jump-list-recent = Recent Folders
workspace-jump-list-recent-files = Recent Files
workspace-reloaded = Reloaded { $names }
workspace-disk-conflicts = { $names } changed on disk and conflict with unsaved changes; switch to each tab to choose which version to keep

## Closing

workspace-notebook-switch-unsaved = Could not switch documents. Save “{ $name }” first.
workspace-close-save-one = Do you want to save the changes you made to “{ $name }”?
workspace-close-save-detail = Your changes will be lost if you don’t save them.
workspace-close-save = Save
workspace-close-more-files = { $count ->
        [one] …and { $count } more file
       *[other] …and { $count } more files
    }
workspace-close-save-many = { $count ->
        [one] Do you want to save the changes to the following { $count } file?
       *[other] Do you want to save the changes to the following { $count } files?
    }
workspace-close-save-all = Save All
workspace-close-dont-save = Don’t Save
workspace-reopen-tab-none = No closed tabs to reopen

## Notices and window

workspace-font-missing-key = Couldn’t use the configured fonts { $fonts }; using the default font instead (press { $key } to open Settings)
workspace-font-missing = Couldn’t use the configured fonts { $fonts }; using the default font instead
workspace-font-missing-item = { $key } “{ $name }”
workspace-font-unusable = This font can’t be used; choose another font
workspace-stdin-title = Standard Input
workspace-stdin-read-failed = Couldn’t read standard input: { $error }
workspace-stdin-truncated = Only the first { $size } MB of standard input was read
workspace-backup-locked = This folder is open in another Plinth window; unsaved changes in this window won’t be backed up automatically
workspace-backup-failed = Couldn’t back up unsaved changes: { $error }
workspace-notebook-more-folders = More Folders…
workspace-notebook-tree-menu = File Tree Options
workspace-search-scope-name = File name
workspace-search-scope-content = Full text
workspace-search-name-results =
    { $files ->
        [one] { $files }{ $more } matching file
       *[other] { $files }{ $more } matching files
    }
workspace-notebook-open-folder = Open Folder…
workspace-search-scope = Scope
workspace-search-start-name = Search note file names
workspace-search-start-content = Search note contents
workspace-search-show-more = Show { $count } more
workspace-tree-name-ascending = Name · A to Z
workspace-tree-name-descending = Name · Z to A
workspace-tree-show-hidden = Show Hidden Files
workspace-notebook-new-tab = New Tab
workspace-notebook-flat-list = Flat List View
workspace-notebook-tree-view = Tree View
workspace-notebook-flat-empty = No notes in this folder yet
workspace-notebook-time-just-now = Just now
workspace-notebook-time-minutes = { $count }m ago
workspace-notebook-time-hours = { $count }h ago
workspace-notebook-time-yesterday = Yesterday
workspace-notebook-time-days = { $count } days ago

properties-copy-yaml = Copy as YAML code block
properties-paste-yaml = Paste YAML code block
properties-conversion-resets = Requires resetting the value

workspace-reload-all-detail = { $count } open files have unsaved changes. Reloading will discard those changes.
workspace-reload-all-discard = Discard Changes and Reload
workspace-save-all-conflicts = { $count } files have conflicts. Resolve them before saving.

workspace-picker-path-not-found = The file does not exist at that path

menu-open-default-app = Open with Default App

menu-copy-image-pixels = Copy Image
menu-copy-link-text = Copy Link Text
menu-copy-link-address = Copy Link Address
menu-image-pixels-copied = Image copied
menu-copy-image-failed = Could not copy the image

menu-copy-folder-prompt = Copy Folder Contents as Markdown
workspace-prompt-no-files = This folder has no eligible text files
workspace-prompt-copied = Copied { $count } text files
workspace-prompt-copied-limited = Copied { $count } text files and reached the clipboard export limit

workspace-tree-modified-order = Modified Time (Newest First)
workspace-tree-manual-order = Manual Order
workspace-new-tab = New tab

# Zhihu reader
zhihu-title = Zhihu
zhihu-prompt-title = Zhihu
zhihu-prompt-placeholder = Paste a question, answer or article link, or type to search
zhihu-prompt-hint = Press Enter on empty for recommendations
zhihu-recommend-title = Zhihu Recommended
zhihu-search-title = Zhihu Search: { $query }
zhihu-column-title = Zhihu Column: { $title }
zhihu-question-stats = { $answers } answers · { $followers } followers
zhihu-voteup = { $count } upvotes
zhihu-comments = { $count } comments
zhihu-save = Save to Workspace
zhihu-expand = Read more ▾
zhihu-collapse = Collapse ▴
zhihu-vote-up = ▲ Upvote { $count }
zhihu-voted-up = ▲ Upvoted { $count }
zhihu-vote-down = ▼ Downvote
zhihu-voted-down = ▼ Downvoted
zhihu-vote-failed = Couldn't vote: { $error }
zhihu-comment-add = Add a comment
zhihu-comments-fold = Hide comments
zhihu-comment-write = Write a comment
zhihu-comments-loading = Loading comments…
zhihu-comments-more = More comments
zhihu-comments-empty = No comments yet.
zhihu-comment-more-replies = { $count } replies in total
zhihu-replies-loading = Loading replies…
zhihu-replies-more = More replies
zhihu-comment-likes = { $count } likes
zhihu-comment-like = Like
zhihu-comment-liked = Liked { $count }
zhihu-like-failed = Couldn't like the comment: { $error }
zhihu-reply = Reply
zhihu-reply-to = replied to
zhihu-comment-title = Comment
zhihu-reply-title = Reply to { $name }
zhihu-comment-placeholder = Be reasonable and kind
zhihu-comment-hint = Press Enter to post
zhihu-comment-posting = Posting comment…
zhihu-comment-posted = Comment posted
zhihu-comment-failed = Couldn't post the comment: { $error }
zhihu-saving = Saving…
zhihu-saved = Saved to { $path }
zhihu-save-failed = Couldn't save: { $error }
zhihu-save-no-workspace = Open a folder first; saved items go to its “知乎” folder
zhihu-save-all = Save All to Workspace
zhihu-saving-all = Saving all { $done } / { $total }
zhihu-save-stop = Stop
zhihu-save-stopping = Stopping…
zhihu-saved-all = Saved { $count } to { $path }
zhihu-saved-all-kept = , kept { $count } already saved
zhihu-saved-all-missing = , { $count } not provided by Zhihu
zhihu-save-all-stopped = Stopped after saving { $count }
zhihu-save-all-failed = Interrupted after saving { $count }; choose Save All again to continue: { $error }
zhihu-grouped = Moved { $count } answers into their question folders
zhihu-group-none = No saved answers to group
zhihu-source = Original
zhihu-all-answers = All answers to this question
zhihu-next-page = Next page →
zhihu-play-video = Play video
zhihu-play-video-named = Play video: { $name }
zhihu-video-opening = Opening video…
zhihu-video-unavailable = No playable video file
zhihu-video-failed = Couldn't get the video file, opening the web page instead: { $error }
zhihu-failed = Couldn't load Zhihu content
zhihu-retry = Retry
zhihu-empty = Nothing here.
zhihu-anonymous = Anonymous
zhihu-kind-answer = Answer
zhihu-kind-article = Article
zhihu-kind-question = Question
zhihu-cookie-no-home = Can't find the home folder to read the Zhihu cookie
zhihu-cookie-missing = No Zhihu cookie: sign in to Zhihu in a browser and sync it with the ccds extension, or write the whole Cookie request header value to { $path }
zhihu-cookie-unreadable = Couldn't read { $path } ({ $error }); write your Zhihu cookie to it
zhihu-cookie-invalid = Zhihu says you're not signed in; the cookie in { $path } is invalid or expired, write a fresh one
zhihu-http-failed = Zhihu request failed (HTTP { $status })
zhihu-network-failed = Couldn't reach Zhihu: { $error }
zhihu-unexpected = Zhihu returned something unrecognized
zhihu-search-in-browser = Search in Browser
