# EXN-03 · 七源匿名可用性实测（独立于产品）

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
