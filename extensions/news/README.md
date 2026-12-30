# 官方资讯：门禁前离线样板

此目录不会被桌面应用加载，没有 fetch/宿主 API 或运行时依赖，也不含真实帖子。七源访问表见 [逐源实证](../../docs/refactor/exn-source-evidence.md)。

- `model.mjs` 实现 V2EX 热门主题格式的纯函数、可注入数据源的快照/排序/隐藏/读标识和稍后读状态。原文导航由未来宿主在明确手势和安全检查通过后完成，本模块不调用浏览器。
- `node --test extensions/news/test/model.test.mjs`：仅手写合成内容，无网络。快照变更只在同源成功时提交。导航离开、停用、隐藏或清除会作废旧请求；在途的本地并发槽直到其完成时才释放。
- 取消/超时需要将来的宿主 transport 配合；快照的独立序列化不表示已实现原子磁盘存储。七源不可用时不得假装成功，不得用 mock 或本模型签收成品。
- `python3 extensions/news/test/check-sources.py [v2ex ...]` 是有意单独、手动执行的公开站点可用性检查，不随构建或测试运行。它只记录体积、状态和计数。请仅在复核需要时少量运行。

## 独立阅读候选包（未在桌面发行包中注册）

- `node extensions/news/build.mjs` 仅用 Node 核心模块从同目录源码生成 `news.adext`。`node extensions/news/build.mjs --check` 逐字节检查是否过期。清单为空权限；独立 Worker 启动时不能取榜、写磁盘或打开外部链接。
- `session.mjs` 只处理按来源键操作的抽象宿主。本文测试以临时内存实现授予合成读写能力。原文只传来源键和条目 ID，不由 UI 指定目标地址；宿主确认打开成功才记为已读。用户离开时停止调度；写入失败显示错误，不报告成功。
- `reader.mjs` 与 `reader.css` 提供中英、浅深色的窄/宽屏看板，纯文本摘要、稍后读、来源显隐及键盘/拖动排序、按源刷新与清除确认。不可用原因按来源显示。不可把匿名访问滚动资讯当成热门榜单。
- 离线单测：`node --test extensions/news/test/*.test.mjs`。浏览器验收：安装项目已有的 `src` 锁定依赖及 Chromium 后执行 `node extensions/news/test/reader.mjs`。后者使用合成内容和空权限打包 Worker，不请求七个原站，也不代表原生磁盘与系统浏览器已接通。

- `html-boards.mjs` 是 IT之家和 GitHub 官方日榜的限量、无 DOM/网络纯解析器。结构变化时只令本源失败。IT之家仅收唯一「日榜」分区的标题与正规文章 ID；GitHub 只收仓库标题路径与简介，可选今日新增星数，不从总星数推算。两项和 V2EX 的原站单次实测数字见逐源实证，不表示已授予线上抓取/再分发权限。
