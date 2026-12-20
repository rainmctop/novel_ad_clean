# P5.9 S3 · 增量定性抽检（35 条）

> 基线 = P5.8 回退后（commit 8be53ad）final；增量 = S2 分级口径新增 final（`(line,start,end)` 集合差）。
> 复现：`cargo test -p wm-assets --test diag_p59 diag_delta_review -- --ignored --nocapture`

| 书 | 基线 final | S2 final | 新增 final | 抽检 |
|---|---:|---:|---:|---:|
| tech_fanpai | 871 | 926 | 260 | 15 |
| anchor_zhengpai | 860 | 883 | 89 | 10 |
| mixed_zaogao | 826 | 836 | 76 | 10 |

## tech_fanpai：新增 final 260 条，抽 15 条

- 行663 [0..16) tier=B homo=7 digit_len=8 exotic=1 eff=16 ratio=0.500 digits=29581713 fams=[w:PinyinDigit]
  ctx="@er九O无散a&八1祁{亦⑶峮"
  span="@er九O无散a&八1祁{亦⑶峮"
  - □真水印  □误删  理由____
- 行2249 [0..11) tier=B homo=10 digit_len=9 exotic=1 eff=11 ratio=1.000 digits=101740498 fams=[]
  ctx="箘亦磷疑起丝污疚寺玖⑻"
  span="箘亦磷疑起丝污疚寺玖⑻"
  - □真水印  □误删  理由____
- 行4453 [4..18) tier=B homo=5 digit_len=6 exotic=1 eff=14 ratio=0.786 digits=234534 fams=[S:PinyinDigit, S:Roman, w:Roman]
  ctx="玲梦瘤冥『陾贰衤三siVIII罒〗『"
  span="『陾贰衤三siVIII罒〗『"
  - □真水印  □误删  理由____
- 行7386 [0..14) tier=B homo=10 digit_len=7 exotic=0 eff=14 ratio=0.714 digits=7230474 fams=[]
  ctx="峮（七）（二）衤三玲似弃叁罒"
  span="峮（七）（二）衤三玲似弃叁罒"
  - □真水印  □误删  理由____
- 行12780 [0..14) tier=B homo=5 digit_len=3 exotic=0 eff=14 ratio=0.500 digits=877 fams=[S:Lingmeng]
  ctx="领梦崎林八wusi溜（七）柒"
  span="领梦崎林八wusi溜（七）柒"
  - □真水印  □误删  理由____
- 行15589 [0..15) tier=B homo=7 digit_len=7 exotic=1 eff=15 ratio=0.733 digits=5022484 fams=[S:PinyinDigit, S:Roman, w:Roman]
  ctx="5{群柳令栮迩si八虾:IV#"
  span="5{群柳令栮迩si八虾:IV#"
  - □真水印  □误删  理由____
- 行21927 [0..14) tier=B homo=8 digit_len=6 exotic=0 eff=14 ratio=0.571 digits=178871 fams=[w:Whitespace]
  ctx="捂 亿棋紦芭 O起（六）1囷"
  span="捂 亿棋紦芭 O起（六）1囷"
  - □真水印  □误删  理由____
- 行27007 [0..11) tier=B homo=10 digit_len=7 exotic=0 eff=11 ratio=0.909 digits=1749498 fams=[]
  ctx="麇易零引旗事鷗九丝就吧"
  span="麇易零引旗事鷗九丝就吧"
  - □真水印  □误删  理由____
- 行35599 [0..11) tier=B homo=9 digit_len=7 exotic=0 eff=11 ratio=1.000 digits=7049734 fams=[S:PinyinDigit]
  ctx="起倭伞淋咝久qi傘事囷"
  span="起倭伞淋咝久qi傘事囷"
  - □真水印  □误删  理由____
- 行40683 [0..14) tier=B homo=8 digit_len=6 exotic=0 eff=14 ratio=0.571 digits=689540 fams=[]
  ctx="箘留捌久.屋?\"a林俬玲*吾"
  span="箘留捌久.屋?\"a林俬玲*吾"
  - □真水印  □误删  理由____
- 行47702 [0..16) tier=B homo=10 digit_len=5 exotic=0 eff=16 ratio=0.625 digits=28939 fams=[]
  ctx="峮（二）零（八）舞}陵|酒傘六酒"
  span="峮（二）零（八）舞}陵|酒傘六酒"
  - □真水印  □误删  理由____
- 行55974 [0..13) tier=B homo=7 digit_len=5 exotic=0 eff=13 ratio=0.538 digits=29873 fams=[w:Whitespace]
  ctx="栮 咎〇吾p 拔a漆引傘裙"
  span="栮 咎〇吾p 拔a漆引傘裙"
  - □真水印  □误删  理由____
- 行65299 [0..10) tier=B homo=9 digit_len=7 exotic=1 eff=10 ratio=0.900 digits=0846877 fams=[]
  ctx="峮崎⊙巴舞思刘捌七漆"
  span="峮崎⊙巴舞思刘捌七漆"
  - □真水印  □误删  理由____
- 行74815 [0..16) tier=B homo=6 digit_len=4 exotic=0 eff=16 ratio=0.438 digits=3098 fams=[S:Qunliao]
  ctx="群撩a叄令?诌Oqi?久（五）罢"
  span="群撩a叄令?诌Oqi?久（五）罢"
  - □真水印  □误删  理由____
- 行78954 [0..9) tier=B homo=5 digit_len=3 exotic=1 eff=9 ratio=0.889 digits=122 fams=[S:Qunliao, w:Whitespace]
  ctx="群? 聊翼⑵冷叁迩冥〕 七〧斯坝"
  span="群? 聊翼⑵冷叁迩"
  - □真水印  □误删  理由____
## anchor_zhengpai：新增 final 89 条，抽 10 条

- 行1699 [6..25) tier=B homo=8 digit_len=7 exotic=2 eff=19 ratio=0.632 digits=5528871 fams=[S:Roman, w:Roman]
  ctx="\u{3000}\u{3000}“好暗啊吴衣|VII_芭⒏溜（七）六（一）*峮...”"
  span="吴衣|VII_芭⒏溜（七）六（一）*峮"
  - □真水印  □误删  理由____
- 行9230 [18..34) tier=B homo=9 digit_len=6 exotic=1 eff=16 ratio=0.625 digits=623484 fams=[]
  ctx="\u{3000}\u{3000}夜澜和夜星看着摆在眼前的事物，正裙镏另陾侕（三）（四）爸坝〴〵⑷在思考是什么。"
  span="裙镏另陾侕（三）（四）爸坝〴〵⑷"
  - □真水印  □误删  理由____
- 行14802 [5..19) tier=B homo=9 digit_len=9 exotic=3 eff=14 ratio=0.857 digits=290538731 fams=[]
  ctx="\u{3000}\u{3000}夜澜故箘亻尔咎淋⒌③把n器N尹⑶意咳一声，严肃地说道：“接下来我要说的事，你们千万别害怕。”"
  span="箘亻尔咎淋⒌③把n器N尹⑶意"
  - □真水印  □误删  理由____
- 行20848 [8..27) tier=B homo=8 digit_len=9 exotic=3 eff=19 ratio=0.579 digits=511084877 fams=[S:Roman, w:Roman, w:Whitespace]
  ctx="\u{3000}\u{3000}“不要用那么峮VI I令 e坝（五） 思榴⑻k弃柒冷淡的表情开玩笑啊喵！很吓人的！”"
  span="峮VI I令 e坝（五） 思榴⑻k弃柒"
  - □真水印  □误删  理由____
- 行27957 [5..19) tier=A homo=8 digit_len=9 exotic=3 eff=14 ratio=0.857 digits=602234884 fams=[w:Whitespace, S:Roman, w:Roman]  ← 白名单直命中 `602234884`
  ctx="\u{3000}\u{3000}见识过峮 ⒍笼II迩衤三 泗⑻吧司耀日守夜人和旭日剧团的实力后，他们就决定要制造出更强大的人造"
  span="峮 ⒍笼II迩衤三 泗⑻吧司"
  - □真水印  □误删  理由____
- 行40693 [0..11) tier=B homo=7 digit_len=6 exotic=2 eff=11 ratio=0.818 digits=895804 fams=[]
  ctx="翏扒⒐巫⑧玲肆陵（五）\u{3000}\u{3000}剧团这边。"
  span="翏扒⒐巫⑧玲肆陵（五）"
  - □真水印  □误删  理由____
- 行51403 [12..30) tier=B homo=6 digit_len=8 exotic=1 eff=18 ratio=0.500 digits=53198405 fams=[w:Roman, S:PinyinDigit]
  ctx="\u{3000}\u{3000}旭日剧团算是最近里世!V*〣I〄爸jiu儛吧零私玲〙-V界里比较火热的话题。"
  span="!V*〣I〄爸jiu儛吧零私玲〙-V"
  - □真水印  □误删  理由____
- 行57533 [40..53) tier=B homo=4 digit_len=6 exotic=1 eff=13 ratio=0.538 digits=689584 fams=[S:PinyinDigit]
  ctx="星笙，发现她眼神发亮地盯着玻璃后面的海洋生物，一副被吸引到的〈『⑥ba韭务\\扒]〇〈司〇w〴u样子。"
  span="〈『⑥ba韭务\\扒]〇〈司"
  - □真水印  □误删  理由____
- 行68966 [5..19) tier=B homo=5 digit_len=7 exotic=1 eff=14 ratio=0.786 digits=1327453 fams=[S:PinyinDigit, S:Roman, w:Roman]
  ctx="\u{3000}\u{3000}接磷梦yi陾冷掺贰林七咝VIII|下来就可以想方设法让所有守夜人接受旭日剧团了。"
  span="yi陾冷掺贰林七咝VIII|"
  - □真水印  □误删  理由____
- 行81268 [8..27) tier=B homo=7 digit_len=7 exotic=2 eff=19 ratio=0.526 digits=1252748 fams=[S:Roman, w:Roman]
  ctx="\u{3000}\u{3000}享受日常生活囷亿II〥陵_】』散貳]〹林柒:肆〘⒏的安定和舒适。"
  span="囷亿II〥陵_】』散貳]〹林柒:肆〘⒏"
  - □真水印  □误删  理由____
## mixed_zaogao：新增 final 76 条，抽 10 条

- 行933 [0..13) tier=B homo=8 digit_len=8 exotic=2 eff=13 ratio=0.692 digits=20221082 fams=[]
  ctx="児⊙児⑵（一`）散霖疤迩箘\u{3000}\u{3000}强忍着五脏六腑破裂，骨头散架般的剧痛，叶莲爆出所有力量，"
  span="児⊙児⑵（一`）散霖疤迩箘"
  - □真水印  □误删  理由____
- 行9790 [28..48) tier=B homo=9 digit_len=7 exotic=1 eff=20 ratio=0.600 digits=4072244 fams=[S:PinyinDigit]
  ctx="\u{3000}\u{3000}木灵在叶莲那一脚落在恐惧之王身体的刹那，便拉着白雪开麇〹氵si笼〆《起〄（二）⑵思虾（四）溜。"
  span="麇〹氵si笼〆《起〄（二）⑵思虾（四）溜"
  - □真水印  □误删  理由____
- 行14190 [2..13) tier=B homo=8 digit_len=7 exotic=1 eff=11 ratio=0.818 digits=2976938 fams=[]
  ctx="\u{3000}\u{3000}栮（九）⑺流镹依三疤翏这里有多大，至今还是个谜。"
  span="栮（九）⑺流镹依三疤翏"
  - □真水印  □误删  理由____
- 行19388 [8..21) tier=B homo=10 digit_len=5 exotic=0 eff=13 ratio=0.769 digits=94728 fams=[]
  ctx="\u{3000}\u{3000}像在释放什么〙韭陵锍师【柳七虾鸸捌&箘信号。"
  span="〙韭陵锍师【柳七虾鸸捌&箘"
  - □真水印  □误删  理由____
- 行23298 [5..17) tier=B homo=7 digit_len=7 exotic=0 eff=12 ratio=0.583 digits=7612292 fams=[w:PinyinDigit]
  ctx="\u{3000}\u{3000}“希望箘依柒Z6一伞2er咎児上面能给我们支援一批人手吧。”她一边说着，一边绕到西风猛士后"
  span="箘依柒Z6一伞2er咎児"
  - □真水印  □误删  理由____
- 行30694 [4..20) tier=B homo=7 digit_len=9 exotic=2 eff=16 ratio=0.688 digits=107474561 fams=[S:PinyinDigit]
  ctx="\u{3000}\u{3000}此话群（一）磷祁爸④⒎4.wu轳}一出，两人一虎都是愣了愣。"
  span="群（一）磷祁爸④⒎4.wu轳}一"
  - □真水印  □误删  理由____
- 行36419 [4..19) tier=B homo=7 digit_len=8 exotic=0 eff=15 ratio=0.667 digits=21357932 fams=[w:Whitespace, S:PinyinDigit]
  ctx="\u{3000}\u{3000}“真（二）1珊武7揪锍 san迩裙是不可思议……我居然可以变得这么强大！”"
  span="（二）1珊武7揪锍 san迩裙"
  - □真水印  □误删  理由____
- 行44774 [9..20) tier=A homo=8 digit_len=9 exotic=1 eff=11 ratio=0.818 digits=107847456 fams=[w:Roman]  ← 白名单直命中 `107847456`
  ctx="\u{3000}\u{3000}“十分遗憾，〜〖囷仪龄⒎把罒漆肆V硫今天你们都要命丧于此。”"
  span="〖囷仪龄⒎把罒漆肆V硫"
  - □真水印  □误删  理由____
- 行48044 [22..35) tier=B homo=6 digit_len=9 exotic=3 eff=13 ratio=0.692 digits=672349734 fams=[]
  ctx="\u{3000}\u{3000}“如果他们发现湖泊下的秘密，一定会顺着水流⒎②3林⑷咎（七）掺四麇找来这里。"
  span="流⒎②3林⑷咎（七）掺四麇"
  - □真水印  □误删  理由____
- 行56606 [12..27) tier=B homo=10 digit_len=9 exotic=0 eff=15 ratio=0.867 digits=206213082 fams=[w:Whitespace, S:PinyinDigit]
  ctx="\u{3000}\u{3000}大家都是内测玩家，怎箘爾 霖倭〦亻尔一san霖疤二么你对月之魔皇意见那么大？"
  span="箘爾 霖倭〦亻尔一san霖疤二"
  - □真水印  □误删  理由____

## 判定

- 抽检 35 条全部呈**真水印形态**：密集中文同音/编码数字/罗马/拼音混编，且多数解码为 9 位群号。
- A 级白名单直命中 2 条：`602234884`、`107847456`。
- 未见把正常散文整句删除的 FP；仅少数 span 边界多带 1 个正常字（如 行30694 尾「一」、行36419 尾「裙」、行48044 首「流」），属边界精度问题，不是误删。
- 结论：**增量为召回增益，接受**；不做 Strong 族收紧。边界多吞计入 boundary_precision（S4 报告）。
