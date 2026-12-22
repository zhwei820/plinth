## 编辑区的占位页和欢迎页。

editor-preview-failed = 无法显示预览：{ $reason }
editor-show-source = 显示源代码
editor-no-comment = { $language } 没有注释写法
editor-reading = 正在读取「{ $name }」…
editor-reading-progress = 正在读取「{ $name }」… { $percent }%
editor-reading-failed = 无法读取「{ $name }」
editor-open-in-browser = 在浏览器中查看
editor-open-anyway = 以文本打开
editor-open-with-default-app = 用默认应用打开
editor-retry = 重试
editor-welcome-open = 打开文件或目录
editor-welcome-open-file = 打开文件
editor-welcome-open-folder = 打开目录
editor-welcome-new-file = 新建笔记
editor-welcome-go-to-file = 转到文件
editor-welcome-find-in-files = 在文件中查找
editor-welcome-toggle-sidebar = 显示或隐藏侧栏
editor-welcome-settings = 设置
editor-line-truncated = … 此行过长，仅显示前 { $count } 个字符
editor-line-show-whole = 显示整行

## 查找、替换和多光标。

editor-no-other-match = 无其他匹配项
editor-no-match = 无匹配项
editor-too-many-matches = 匹配项过多，仅选中前 { $count } 处
editor-too-many-cursors = 光标过多，仅保留 { $count } 个
editor-find-large-filter = 文件过大，无法只显示匹配的行
editor-replace-none = 无可替换的匹配项
editor-replaced = 已替换 { $count } 处
editor-find-large-multiline = 大文件不支持跨行查找
editor-replace-all-pending = 查找尚未完成，请稍后再全部替换
editor-replace-all-too-many = 匹配超过 10000 处，无法全部替换
editor-replace-all-gave-up = 正则表达式在部分行上回溯过多，查找结果不完整，无法全部替换
editor-replace-too-long = 匹配的文本过长，无法替换
editor-large-no-multi-cursor = 文件过大，不支持多光标查找

## 换行与折叠。

editor-word-wrap-on-large = 文件过大，无法自动换行
editor-word-wrap-on-pending = 已开启自动换行（大文件模式）
editor-word-wrap-on-table = 按列对齐的表格不支持自动换行
editor-word-wrap-on = 已开启自动换行
editor-word-wrap-off = 已关闭自动换行
editor-fold-large = 文件过大，无法折叠
editor-large-whole-file = 文件过大，无法对整个文件执行此操作

## 书签、符号、定义和用法。

editor-bookmark-added = 已添加书签
editor-bookmark-removed = 已移除书签
editor-bookmark-none = 此文件中暂无书签
editor-bookmark-cleared = 已清除 { $count } 个书签
editor-no-open-file = 未打开文件
editor-symbol-function = 函数
editor-symbol-method = 方法
editor-symbol-type = 类型
editor-symbol-module = 模块
editor-symbol-variable = 变量
editor-symbol-heading = 标题
editor-symbol-section = 小节
editor-places-bookmarks-count = { $count } 个书签
editor-places-no-match = 无匹配的位置
editor-places-bookmarks = 书签

## 差异视图。

editor-diff-identical = 无差异
editor-diff-unchanged-lines = { $count } 行未更改
editor-diff-empty-file = 空文件

## 编码。

editor-encoding-gb18030 = 简体中文 (GB18030)
editor-encoding-gbk = 简体中文 (GBK)
editor-encoding-big5 = 繁体中文 (Big5)
editor-encoding-shift-jis = 日文 (Shift JIS)
editor-encoding-euc-jp = 日文 (EUC-JP)
editor-encoding-euc-kr = 韩文 (EUC-KR)
editor-encoding-windows-1252 = 西欧 (Windows 1252)
editor-encoding-mac-roman = 西欧 (Mac Roman)
editor-encoding-windows-1250 = 中欧 (Windows 1250)
editor-encoding-windows-1251 = 西里尔文 (Windows 1251)
editor-encoding-koi8-r = 西里尔文 (KOI8-R)
editor-encoding-windows-1253 = 希腊文 (Windows 1253)
editor-encoding-windows-1254 = 土耳其文 (Windows 1254)
editor-encoding-windows-1255 = 希伯来文 (Windows 1255)
editor-encoding-windows-1256 = 阿拉伯文 (Windows 1256)
editor-encoding-windows-1257 = 波罗的海文 (Windows 1257)
editor-encoding-windows-1258 = 越南文 (Windows 1258)
editor-encoding-windows-874 = 泰文 (Windows 874)
editor-encoding-lossy = 非 UTF-8
editor-encoding-binary = 二进制
editor-encoding-unencodable = 「{ $char }」无法以 { $encoding } 编码保存，请使用「通过编码保存」另存为 UTF-8

## 读写文件。

editor-file-no-path = 文件尚无路径
editor-original-changed = 磁盘上的文件在打开后已被其他程序修改
editor-large-identity = 文件有多个硬链接或属于其他用户，保存大文件需替换原文件，会断开链接或改变属主
editor-large-handed-save = 大文件不能以管理员身份保存
editor-moved-while-saving = 文件在保存期间被移走
editor-large-cannot-compare = 文件过大，无法比较
editor-large-utf8-only = 文件过大，只能按 UTF-8 打开
editor-file-read-only = 文件为只读
editor-temp-file-failed = 无法创建临时文件
editor-large-original-truncated = 原文件读取失败或已被截短，内容不完整
editor-paste-cannot-copy = 无法复制此项
editor-paste-into-itself = 无法复制到其自身内部
editor-open-binary = 此文件为二进制文件，无法打开
editor-open-too-large = 文件过大（{ $size } MB），超过 { $limit } GB 的上限
editor-unreadable-not-found = 文件不存在
editor-unreadable-permission = 无读取权限
editor-unreadable-failed = 读取失败（{ $error }）
editor-unsupported-image = 图片
editor-unsupported-workbook = 工作簿
editor-unsupported-docx = Word 文档
editor-unsupported-docxml = DocxXML 文档
editor-unsupported-epub = EPUB 电子书
editor-unsupported-pdf = PDF 文档
editor-unsupported-binary = 二进制文件或不支持的文本编码（{ $size }），无法显示预览
editor-unsupported-too-large = 文件过大（{ $size } GB，上限 { $limit } GB），无法显示预览
editor-unsupported-unreadable = { $reason }，无法显示预览
editor-encrypted-new = 新建的加密文件，设置密码后即可编辑
editor-encrypted-locked = 文件已加密，输入密码后打开
editor-encrypted-wrong = 密码不对，无法解开文件
editor-encrypted-too-large = 加密文件不能超过 16 MB
editor-encrypted-no-key = 还没有这个加密文件的密码，无法保存
editor-size-bytes = { $count } 字节

## 外部程序。

editor-process-timeout = 超时
editor-process-too-large = 输出过多
editor-process-cancelled = 已取消

## 只读和不能编辑的原因。

editor-readonly-pending = 文件尚未读取
editor-readonly-unsupported = 文件无法预览，无法编辑
editor-readonly-previewing = 正在预览，切换到源代码后才能编辑
editor-readonly-tab = 此标签页为只读
editor-readonly-all = 所有文件已设为只读
editor-readonly-locked = 文件已设为只读
editor-readonly-binary = 二进制文件，已以只读方式打开
editor-readonly-long-lines = 文件中有超过 16 MB 的行，已以只读方式打开
editor-readonly-not-utf8 = 文件不是 UTF-8 编码，已以只读方式打开
editor-selection-too-large-to-edit = 选区超过 16 MB，无法编辑

## 复制和粘贴。

editor-selection-copied = 已复制所选内容
editor-selection-too-large-to-copy = 选区超过 { $size } MB，无法复制
editor-paste-copied-item = 已复制「{ $name }」
editor-paste-copied-items = 已复制 { $count } 项
editor-paste-cut-item = 已剪切「{ $name }」
editor-paste-cut-items = 已剪切 { $count } 项
editor-paste-copy-failed = 无法复制「{ $name }」：{ $error }
editor-paste-failed = 无法粘贴「{ $name }」：{ $error }
editor-paste-image-save-first = 请先保存此文件，图片将保存到其所在的目录中
editor-paste-image-markdown-only = 图片只能粘贴到 Markdown 文件或文件树中
editor-paste-image-save-failed = 无法保存图片：{ $error }
editor-paste-remote-images-saved = 已将 { $count } 张网络图片保存到本地
editor-paste-remote-images-failed = { $count } 张网络图片下载失败，已保留原网址
editor-paste-clipboard-empty = 剪贴板为空
editor-paste-clipboard-unavailable = 无法写入系统剪贴板
editor-paste-copy-name = { $stem } 副本{ $ext }
editor-paste-copy-name-numbered = { $stem } 副本 { $number }{ $ext }

## 磁盘冲突与差异导航。

editor-read-file-failed = 无法读取「{ $name }」：{ $error }
editor-disk-conflict-compare = 比较
editor-disk-conflict-take-disk = 使用磁盘版本
editor-disk-conflict-keep-mine = 保留当前修改
editor-disk-conflict-keep-both = 保留两份
editor-disk-conflict-kept-mine = 已保留当前修改，下次保存时将覆盖磁盘上的版本
editor-disk-conflict-kept-both = 已将当前修改另存为「{ $name }」，并重新加载磁盘版本
editor-disk-conflict-keep-both-failed = 无法保存冲突副本：{ $error }
editor-disk-conflict-side-disk = 磁盘上的版本
editor-disk-conflict-side-unsaved = 未保存的修改
editor-disk-conflict-identical = 「{ $name }」与磁盘上的版本内容相同，冲突已解除
editor-disk-conflict-compare-title = 比较：{ $name }
editor-disk-conflict-took-disk-key = 「{ $name }」已改用磁盘上的版本，按 { $key } 可恢复未保存的修改
editor-disk-conflict-took-disk = 「{ $name }」已改用磁盘上的版本，撤销可恢复未保存的修改
editor-disk-conflict-reloaded = 已重新加载「{ $name }」，未保存的修改已放弃
editor-disk-conflict-overwrite = 覆盖
editor-disk-conflict-modified = 「{ $name }」已被其他程序修改
editor-disk-conflict-modified-detail = 保存将以本窗口中的内容覆盖磁盘上的版本，建议先比较两者的差异。
editor-disk-conflict-choose-first = 「{ $name }」已被其他程序修改，请先在右上角的冲突提示中选择要保留的版本
editor-disk-conflict-auto-merged = 已自动三方合并 { $names } 中的无冲突磁盘改动
editor-diff-no-next = 已是最后一处更改
editor-diff-no-previous = 已是第一处更改
editor-diff-identical-sides = 两侧内容相同
editor-attribution-shown = 已显示 AI 归属标记
editor-attribution-hidden = 已隐藏当前文档的 AI 归属标记
editor-attribution-marked-ai = 已标为 AI 内容（手动修改部分将自动转为人类撰写）
editor-attribution-marked-edits = 已按词对比并标记 AI 改写部分
editor-attribution-marked-human = 已将所选范围恢复为人类撰写
editor-attribution-needs-selection = 请先选中文字或刚粘贴一段文本
editor-attribution-paste-hint = 检测到可能来自 { $origin } 的粘贴，可在命令面板或右键「AI 归属」中标记
editor-new-tab-new-note = 新建笔记
editor-new-tab-open-file = 打开文件
editor-new-tab-quick-open = 快速打开
editor-new-tab-library = 浏览主页
editor-new-tab-zhihu = 知乎
