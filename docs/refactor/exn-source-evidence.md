# EXN-03 · 七源匿名可用性实测（独立于产品）

## 2026-12-31 23:38 北京时间 · Windows 资讯 1.2.0

[TabKeep](https://github.com/b1each232425/TabKeep/blob/5260ce30819e06ec091e9b3d53cebe289438ef36/backend/services/news/hot_board.py) 通过后端发起请求，失败时可能保留标为 stale 的快照。[RSSHub 知乎](https://github.com/DIYgod/RSSHub/blob/master/lib/routes/zhihu/hot.ts) 可选 Cookie，[综合热门](https://github.com/DIYgod/RSSHub/blob/master/lib/routes/bilibili/popular.ts) 与全站排行榜口径不同。

此前两站仅有跳转，未测 TabKeep 对应榜单的实际响应。本次隔离单次取样与打包 Worker 模块验证均使用 WinHTTP 自动代理，不带登录态，不跟随重定向。只核对计数与标识，未保存原始响应。

| 来源与路径 | 观测 |
| --- | --- |
| 知乎热榜 · `api.zhihu.com/topstory/hot-list?limit=20` | HTTP 200，61,936 字节。实际返回 30 个问题，其中 28 个 ID 超出 JS 安全整数。用 JSON 原始数字文本构造问题链接，打包模块解析 30/30，逐条与问题 URL 核对一致。 |
| 哔哩哔哩全站排行榜 · `api.bilibili.com/x/web-interface/ranking/v2?rid=0&type=all` | 首次 HTTP 200，169,410 字节，业务码 0，100/100 条具有标题与 BV 号。打包模块实测进入受限分支，未取得该次榜单。未尝试绕过限制，成功解析与旧快照保留另用合成样本验证。 |

[知乎](https://api.zhihu.com/robots.txt) 与 [哔哩哔哩](https://api.bilibili.com/robots.txt) 均限制自动抓取。两站仅由用户逐源点击读取，面板打开、重新可见和批量检查均不发起榜单请求。登录仅在系统浏览器原站完成。匿名响应只证明当次连通，使用授权、持续可用性、完整原生交互和独立审查仍待确认。

## 2026-12-31 23:25 北京时间 · Windows 资讯 1.1.0

按 [TabKeep 平台适配](https://github.com/b1each232425/TabKeep/blob/5260ce30819e06ec091e9b3d53cebe289438ef36/backend/services/news/hot_board.py) 核对公开端点。实测使用本机 WinHTTP，不使用浏览器 Cookie、用户凭据、远程聚合站或重定向。仅资讯使用系统代理，未改系统设置。

| 来源 | 实测与边界 |
| --- | --- |
| V2EX | 同一官方热门接口，强制直连 8.01 秒超时（12002），自动代理约 0.49 秒返回 200 和 10 条。原解析器通过。 |
| 微博 | [访客热搜](https://api.weibo.cn/2/guest/search/hot/word) 的 robots 返回 404，样本 HTTP 200、5,325 字节。按 data 数组显示 52 条。 |
| 百度 | [实时榜 JSON](https://top.baidu.com/api/board?platform=wise&tab=realtime) 的 robots 返回 404，样本 HTTP 200、25,873 字节。51 条中去除置顶后 50 条。 |
| IT之家、GitHub | 独立 WebView2 运行分别解析 12、11 条。 |
| 知乎 | [API 主机规则](https://api.zhihu.com/robots.txt) 对通用客户端禁止自动抓取。[数据开放平台](https://developer.zhihu.com/) 需另行授权。 |
| 哔哩哔哩 | [API 主机规则](https://api.bilibili.com/robots.txt) 禁止通用抓取。公开[热门页面](https://www.bilibili.com/v/popular/all)和排行榜 HTML 仅有页面框架，无可解析的视频 ID。 |

后两项仅提供外部官网入口，需主动点击并确认。以上为一次取样，未确认上游刷新周期与可用性承诺。正式验收仍待独审。

## 初次调查（历史）

2026-12-31 00:13–00:15 北京。手动运行 `python3 extensions/news/test/check-sources.py [来源键]`，先查各源 robots，再以自报 AgentDeck SourceCheck 的客户端作少量公开 GET。无账号、Cookie、凭据、代理服务、真实用户资料、重定向跟随或规避访问限制；不落盘响应和条目，不在 CI 拉真实榜单。下列数字仅是一次观测，不代表已授权再分发、更新周期或客户端已接通。各源未确认上游更新频率，本地 30 分钟复用窗口不是平台的更新频率。

|来源与口径|官方入口/条件|直接请求和受阻项|
|---|---|---|
|知乎 · 热榜|[榜单](https://www.zhihu.com/hot)、[robots](https://www.zhihu.com/robots.txt)、[官方开放平台](https://developer.zhihu.com/)、[计费](https://developer.zhihu.com/docs?key=billing_price)|robots 200，公开榜入口不向本客户端开放，未请求榜单。官方 hot_list 要求个人 Access Secret，超出当前匿名设计，不接入。|
|微博 · 热搜|[候选入口](https://weibo.com/ajax/side/hotSearch)、[robots](https://weibo.com/robots.txt)、[官方开放平台要求](https://open.weibo.com/cli/quickstart)|robots 200，未请求榜单。官方开发者服务需认证、授权和额度，不将用户登录态当作依赖。|
|百度 · 实时热搜|[实时榜](https://top.baidu.com/board?tab=realtime)、[官方口径](https://top.baidu.com/board?page=rule&tab=realtime)|robots 404；榜页 503 text/plain，停止。未证实实测可解析；不以搜索页或聚合站替代。|
|哔哩哔哩 · 热门视频|[候选接口](https://api.bilibili.com/x/web-interface/popular)、[robots](https://api.bilibili.com/robots.txt)、[开放平台文档](https://openhome.bilibili.com/doc)|robots 200 并禁止该请求，未请求热门榜。开放平台列出经授权的服务，未验证匿名热门视频榜接口。|
|V2EX · 热门主题|[官方接口](https://www.v2ex.com/api/topics/hot.json)、[API 条款及入口](https://www.v2ex.com/p/7v9TEc53)|robots 200；JSON 200，77,894 字节、10/10 项有 ID 和标题。不复制正文、作者或评论；以正整数主题 ID 构造原站链接，回复数独立计数。00:21 将该官方响应通过 stdin 交给本仓库 JS 样板，10 条均解析成功，只输出计数、不落盘原文。仍需宿主安全和用途复核。|
|IT之家 · 日榜|[移动版官方榜单](https://m.ithome.com/rankm/)、[robots](https://m.ithome.com/robots.txt)|00:15：robots 200，HTML 200，76,079 字节；有独立的日/周榜及热评，多榜共 48 次文章链接匹配（不是日榜 48 条）。[滚动新闻](https://www.ithome.com/list/)另测 HTML 200，仅时间线，已排除。00:51 用同仓离线解析器抽出唯一「日榜」分区的 12/12 条有标题文章，未混入周榜、热评、月榜；76,079 字节。|
|GitHub Trending · 日榜|[日榜](https://github.com/trending)、[robots](https://github.com/robots.txt)、[使用政策](https://docs.github.com/en/site-policy/acceptable-use-policies/github-acceptable-use-policies)|robots 200；HTML 200，606,374 字节，16 个仓库行。今日增长与总星数分列，缺项不得编造；00:51 用同仓解析器取得 16/16 条仓库、16 条有独立今日新增星数；606,374 字节。缺少每日增量则留空。|

**阶段结论**：V2EX 是最合适的首个匿名 JSON 样板。IT之家和 GitHub 官方日榜解析器已用原站匿名响应验证，分别 12、16 条；不能由 HTTP 200 推断生产接入通过。其余四个来源保持受限/暂不可用，不填充模拟新闻。注册账号、购买授权、添加集中代理或变更范围都要另议。禁止改用未获许可的镜像。当前未交付生产网络、浏览器跳转或本地读写；不能关闭 #9。
