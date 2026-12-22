## Editor placeholders and welcome page.

editor-preview-failed = Couldn’t show the preview: { $reason }
editor-show-source = Show Source
editor-no-comment = { $language } has no comment syntax
editor-reading = Reading “{ $name }”…
editor-reading-progress = Reading “{ $name }”… { $percent }%
editor-reading-failed = Couldn’t load “{ $name }”
editor-open-in-browser = View in Browser
editor-open-anyway = Open as Text
editor-open-with-default-app = Open with Default App
editor-retry = Retry
editor-welcome-open = Open File or Folder
editor-welcome-open-file = Open File
editor-welcome-open-folder = Open Folder
editor-welcome-new-file = New Note
editor-welcome-go-to-file = Go to File
editor-welcome-find-in-files = Find in Files
editor-welcome-toggle-sidebar = Show or Hide Sidebar
editor-welcome-settings = Settings
editor-line-truncated = … Line too long; showing the first { $count } characters
editor-line-show-whole = Show Whole Line

## Find, replace, and multiple cursors.

editor-no-other-match = No other matches
editor-no-match = No matches
editor-too-many-matches = Too many matches; selected only the first { $count }
editor-too-many-cursors = Too many cursors; kept only { $count }
editor-find-large-filter = The file is too large to show only matching lines
editor-replace-none = No matches to replace
editor-replaced = Replaced { $count ->
        [one] { $count } occurrence
       *[other] { $count } occurrences
    }
editor-find-large-multiline = Multiline search isn’t supported in large files
editor-replace-all-pending = Search isn’t finished yet; try Replace All again shortly
editor-replace-all-too-many = More than 10,000 matches; can’t replace all
editor-replace-all-gave-up = The regular expression backtracked too much on some lines, so the results are incomplete; can’t replace all
editor-replace-too-long = The matched text is too long to replace
editor-large-no-multi-cursor = The file is too large for multi-cursor search

## Word wrap and folding.

editor-word-wrap-on-large = File too large to wrap
editor-word-wrap-on-pending = Word wrap on (large file mode)
editor-word-wrap-on-table = Column-aligned tables can’t be wrapped
editor-word-wrap-on = Word wrap on
editor-word-wrap-off = Word wrap off
editor-fold-large = The file is too large to fold
editor-large-whole-file = The file is too large for this operation on the whole file

## Bookmarks, symbols, definitions, and usages.

editor-bookmark-added = Bookmark added
editor-bookmark-removed = Bookmark removed
editor-bookmark-none = No bookmarks in this file
editor-bookmark-cleared = Cleared { $count ->
        [one] { $count } bookmark
       *[other] { $count } bookmarks
    }
editor-no-open-file = No open file
editor-symbol-function = Function
editor-symbol-method = Method
editor-symbol-type = Type
editor-symbol-module = Module
editor-symbol-variable = Variable
editor-symbol-heading = Heading
editor-symbol-section = Section
editor-places-bookmarks-count = { $count ->
        [one] { $count } bookmark
       *[other] { $count } bookmarks
    }
editor-places-no-match = No matching locations
editor-places-bookmarks = Bookmarks

## Diff view.

editor-diff-identical = No Differences
editor-diff-unchanged-lines = { $count ->
        [one] { $count } unchanged line
       *[other] { $count } unchanged lines
    }
editor-diff-empty-file = Empty File

## Encodings.

editor-encoding-gb18030 = Simplified Chinese (GB18030)
editor-encoding-gbk = Simplified Chinese (GBK)
editor-encoding-big5 = Traditional Chinese (Big5)
editor-encoding-shift-jis = Japanese (Shift JIS)
editor-encoding-euc-jp = Japanese (EUC-JP)
editor-encoding-euc-kr = Korean (EUC-KR)
editor-encoding-windows-1252 = Western (Windows 1252)
editor-encoding-mac-roman = Western (Mac Roman)
editor-encoding-windows-1250 = Central European (Windows 1250)
editor-encoding-windows-1251 = Cyrillic (Windows 1251)
editor-encoding-koi8-r = Cyrillic (KOI8-R)
editor-encoding-windows-1253 = Greek (Windows 1253)
editor-encoding-windows-1254 = Turkish (Windows 1254)
editor-encoding-windows-1255 = Hebrew (Windows 1255)
editor-encoding-windows-1256 = Arabic (Windows 1256)
editor-encoding-windows-1257 = Baltic (Windows 1257)
editor-encoding-windows-1258 = Vietnamese (Windows 1258)
editor-encoding-windows-874 = Thai (Windows 874)
editor-encoding-lossy = Non-UTF-8
editor-encoding-binary = Binary
editor-encoding-unencodable = “{ $char }” can’t be saved in { $encoding }; use “Save with Encoding” to save as UTF-8

## Reading and writing files.

editor-file-no-path = The file has no path yet
editor-original-changed = The file on disk was changed by another program after it was opened
editor-large-identity = The file has multiple hard links or belongs to another user, and saving a large file replaces it, which would break the links or change the owner
editor-large-handed-save = Large files can’t be saved as administrator
editor-moved-while-saving = The file was moved while it was being saved
editor-large-cannot-compare = The file is too large to compare
editor-large-utf8-only = The file is too large; it can only be opened as UTF-8
editor-file-read-only = The file is read-only
editor-temp-file-failed = Couldn’t create a temporary file
editor-large-original-truncated = Reading the original file failed or it was truncated; the content is incomplete
editor-paste-cannot-copy = Can’t copy this item
editor-paste-into-itself = Can’t copy an item into itself
editor-open-binary = This file is binary and can’t be opened
editor-open-too-large = The file is too large ({ $size } MB); the limit is { $limit } GB
editor-unreadable-not-found = The file doesn’t exist
editor-unreadable-permission = No permission to read the file
editor-unreadable-failed = Reading failed ({ $error })
editor-unsupported-image = Image
editor-unsupported-workbook = Workbook
editor-unsupported-docx = Word document
editor-unsupported-docxml = DocxXML document
editor-unsupported-epub = EPUB book
editor-unsupported-pdf = PDF document
editor-unsupported-binary = Binary file or unsupported text encoding ({ $size }); can’t show a preview
editor-unsupported-too-large = The file is too large ({ $size } GB, limit { $limit } GB) to show a preview
editor-unsupported-unreadable = { $reason }; can’t show a preview
editor-encrypted-new = New encrypted file; set a password to start editing
editor-encrypted-locked = This file is encrypted; enter the password to open it
editor-encrypted-wrong = Wrong password; the file can’t be decrypted
editor-encrypted-too-large = Encrypted files can’t be larger than 16 MB
editor-encrypted-no-key = No password for this encrypted file; it can’t be saved
editor-size-bytes = { $count ->
        [one] { $count } byte
       *[other] { $count } bytes
    }

## External programs.

editor-process-timeout = Timed out
editor-process-too-large = Too much output
editor-process-cancelled = Cancelled

## Why a document is read-only or can’t be edited.

editor-readonly-pending = The file hasn’t been read yet
editor-readonly-unsupported = The file can’t be previewed or edited
editor-readonly-previewing = Previewing; switch to the source to edit
editor-readonly-tab = This tab is read-only
editor-readonly-all = All files are set to read-only
editor-readonly-locked = The file is set to read-only
editor-readonly-binary = Binary file; opened as read-only
editor-readonly-long-lines = The file has lines longer than 16 MB; opened as read-only
editor-readonly-not-utf8 = The file isn’t UTF-8 encoded; opened as read-only
editor-selection-too-large-to-edit = The selection is larger than 16 MB and can’t be edited

## Copy and paste.

editor-selection-copied = Copied selection
editor-selection-too-large-to-copy = The selection is larger than { $size } MB and can’t be copied
editor-paste-copied-item = Copied “{ $name }”
editor-paste-copied-items = { $count ->
        [one] Copied { $count } item
       *[other] Copied { $count } items
    }
editor-paste-cut-item = Cut “{ $name }”
editor-paste-cut-items = { $count ->
        [one] Cut { $count } item
       *[other] Cut { $count } items
    }
editor-paste-copy-failed = Couldn’t copy “{ $name }”: { $error }
editor-paste-failed = Couldn’t paste “{ $name }”: { $error }
editor-paste-image-save-first = Save this file first; the image will be saved in its folder
editor-paste-image-markdown-only = Images can only be pasted into Markdown files or the file tree
editor-paste-image-save-failed = Couldn’t save the image: { $error }
editor-paste-remote-images-saved = Saved { $count } web image(s) locally
editor-paste-remote-images-failed = Couldn’t download { $count } web image(s); the original links were kept
editor-paste-clipboard-empty = The clipboard is empty
editor-paste-clipboard-unavailable = Couldn’t write to the system clipboard
editor-paste-copy-name = { $stem } copy{ $ext }
editor-paste-copy-name-numbered = { $stem } copy { $number }{ $ext }

## Disk conflicts & diff navigation.

editor-read-file-failed = Couldn’t read “{ $name }”: { $error }
editor-disk-conflict-compare = Compare
editor-disk-conflict-take-disk = Use Version on Disk
editor-disk-conflict-keep-mine = Keep My Changes
editor-disk-conflict-keep-both = Keep Both
editor-disk-conflict-kept-mine = Kept your changes; the next save will overwrite the version on disk
editor-disk-conflict-kept-both = Saved your changes to “{ $name }” and reloaded the disk version
editor-disk-conflict-keep-both-failed = Could not save conflict copy: { $error }
editor-disk-conflict-side-disk = Version on Disk
editor-disk-conflict-side-unsaved = Unsaved Changes
editor-disk-conflict-identical = “{ $name }” matches the version on disk; the conflict is resolved
editor-disk-conflict-compare-title = Compare: { $name }
editor-disk-conflict-took-disk-key = “{ $name }” now uses the version on disk. Press { $key } to restore your unsaved changes
editor-disk-conflict-took-disk = “{ $name }” now uses the version on disk. Undo to restore your unsaved changes
editor-disk-conflict-reloaded = Reloaded “{ $name }”; unsaved changes were discarded
editor-disk-conflict-overwrite = Overwrite
editor-disk-conflict-modified = “{ $name }” was modified by another app
editor-disk-conflict-modified-detail = Saving will overwrite the version on disk with the contents of this window. Consider comparing the two first.
editor-disk-conflict-choose-first = “{ $name }” was modified by another app. First choose which version to keep in the conflict notice at the top right
editor-disk-conflict-auto-merged = Auto-merged non-overlapping disk changes into { $names }
editor-diff-no-next = Already at the last change
editor-diff-no-previous = Already at the first change
editor-diff-identical-sides = Both sides are identical
editor-attribution-shown = AI attribution highlights shown
editor-attribution-hidden = AI attribution highlights hidden for this document
editor-attribution-marked-ai = Marked as AI content (manual edits revert to human)
editor-attribution-marked-edits = Marked AI-modified words via diff
editor-attribution-marked-human = Marked selection as human-authored
editor-attribution-needs-selection = Select text or paste first to mark attribution
editor-attribution-paste-hint = Paste looks like it came from { $origin }; mark it via AI Attribution if desired
editor-new-tab-new-note = New note
editor-new-tab-open-file = Open file
editor-new-tab-quick-open = Quick open
editor-new-tab-library = Browse library
editor-new-tab-zhihu = Zhihu
