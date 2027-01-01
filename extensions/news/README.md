# 官方资讯

Windows 打包脚本 `src-tauri/packaging.ps1` 以 `--desktop` 生成独立的 `backend/news.adext`，通过 `news-panel` 编入桌面程序。使用锁定版本的 Wry 隔离补丁，见 [prepare-wry.ps1](../native-proof/prepare-wry.ps1)。普通未打补丁的开发构建不注册此面板。不要把离线测试包手工放进用户目录。

在「扩展中心 → 资讯中心」确认域名和保存范围后启用。授权绑定包摘要，升级包内容需重新授权。停用移除授权及固定入口，保留快照。需要删除阅读数据时，先在「管理榜单」中清除。

- 资讯 1.3.0 打开面板时按需加载 V2EX、IT之家、GitHub、微博访客热搜、百度实时榜。使用 Windows 自动代理，每次至多 2 MiB，不跟随重定向、不带登录态。微博与百度用热词构造搜索链接，忽略接口提供的跳转地址。知乎热榜和哔哩哔哩全站排行榜需在卡片上点「读取榜单」，已有快照时点「刷新」。受限时保留上次成功结果，可点「打开官网」在浏览器登录查看。浏览器登录态不会传给插件，也不会改变应用内请求。见[逐源实证](../../docs/refactor/exn-source-evidence.md)。
- 热榜卡片预览前五条，点「查看全部」进入单榜。悬停或键盘聚焦条目可直接加入稍后读。返回时恢复榜单位置和焦点。
- [宿主](../../src-tauri/src/extensions/news.rs)按实例校验读写。会话关闭后拒绝迟到结果，已发起的同步请求受 WinHTTP 时限约束。原文须匹配已保存条目和允许的 HTTPS 地址，并在系统确认后打开。
- [面板](../../src-tauri/src/extensions/news-shell.js)通过私有端口与沙箱通信。插件脚本不进入主页面。授权、打开、刷新、稍后读、隐藏、关闭重开、停用须在隔离 Windows 实例中验证。

## 离线验证

- `node --test extensions/news/test/model.test.mjs`：仅手写合成内容，无网络。快照变更只在同源成功时提交。导航离开、停用、隐藏或清除会作废旧请求；在途的本地并发槽直到其完成时才释放。
- 七源不可用时不得假装成功，不得用 mock 或本模型签收成品。
- `python3 extensions/news/test/check-sources.py [v2ex ...]` 是有意单独、手动执行的公开站点可用性检查，不随构建或测试运行。它只记录体积、状态和计数。请仅在复核需要时少量运行。

## 零权限测试包

- `node extensions/news/build.mjs` 仅用 Node 核心模块从同目录源码生成 `news.adext`。`node extensions/news/build.mjs --check` 逐字节检查是否过期。清单为空权限；独立 Worker 启动时不能取榜、写磁盘或打开外部链接。
- `session.mjs` 只处理按来源键操作的抽象宿主。本文测试以临时内存实现授予合成读写能力。原文只传来源键和条目 ID，不由 UI 指定目标地址；宿主确认打开成功才记为已读。用户离开时停止调度；写入失败显示错误，不报告成功。
- `reader.mjs` 与 `reader.css` 提供中英、浅深色的窄/宽屏看板，纯文本摘要、稍后读、来源显隐及键盘/拖动排序、按源刷新与清除确认。不可用原因按来源显示。不可把匿名访问滚动资讯当成热门榜单。
- 离线单测：`node --test extensions/news/test/*.test.mjs`。浏览器验收：安装项目已有的 `src` 锁定依赖及 Chromium 后执行 `node extensions/news/test/reader.mjs`。可用 EXN_CHROMIUM 指定本机浏览器可执行文件。后者使用合成内容和空权限打包 Worker，不请求七个原站，也不代表原生磁盘与系统浏览器已接通。

- `html-boards.mjs` 是 IT之家和 GitHub 官方日榜的限量、无 DOM/网络纯解析器。结构变化时只令本源失败。IT之家仅收唯一「日榜」分区的标题与正规文章 ID；GitHub 只收仓库标题路径与简介，可选今日新增星数，不从总星数推算。两项和 V2EX 的原站单次实测数字见逐源实证，不表示已授予线上抓取/再分发权限。
