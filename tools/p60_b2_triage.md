# P6.0 S3 · B2a/B2c 三分（只读）

> 复现：`cargo test -p wm-assets --test b2_triage_p60 -- --ignored --nocapture`
> 目标：`/tmp/uniq_anchor.tsv`、`/tmp/uniq_mixed.tsv`（report 长片段且全书唯一定位）。
> 判据：B2-1 final 解码命中白名单而 target 不命中；B2-2 多出部分含 normal CJK 或命中 Gate1 FP；
> B2-3 其余（多出部分全为 CORE/SUPP/符号，且两侧解码均不命中白名单）。

## 1. 三类计数

| 书 | 桶 | B2-1 标签错 | B2-2 引擎过宽 | B2-3 存疑 | 合计 |
|---|---|---:|---:|---:|---:|
| anchor_zhengpai | B2a | 14 | 33 | 35 | 82 |
| anchor_zhengpai | B2c | 4 | 12 | 20 | 36 |
| mixed_zaogao | B2a | 14 | 25 | 54 | 93 |
| mixed_zaogao | B2c | 3 | 3 | 13 | 19 |

**合计**：B2-1=35、B2-2=73、B2-3=122。

## 2. 可回收估算

- B2-1（35 条）：target 标签过短/错位，**凭解码证据修 target** 后可直接转为命中。
- B2-2（73 条）：引擎过宽，需按多出字符类别修收缩/截断，可回收一部分（IoU≥0.8 即可）。
- B2-3（122 条）：两侧均无白名单证据，多为编码数字碎片，**存疑等裁决**，不计入可回收。
- 召回缺口：anchor 需 634−570=64 条、mixed 需 643−604=39 条；B2-1+B2-2 理论可覆盖。

## 3. 逐条证据

格式：`书|桶|类|行号|target|final|两侧解码与白名单匹配|多出部分与字符分类|normalCJK|gate1`

### anchor_zhengpai · B2-1（18 条）

```
anchor_zhengpai|B2c|B2-1|行15389(engine15389)|t=[18,28) "〤〈疑〇医鳍⑷邬玖四"|f=[19,30) "〈疑〇医鳍⑷邬玖四诌捌"|digits_t=41174594(None:) digits_f=11745948(RepairMissing:117459478)|extra="诌捌" cats={"CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-1|行27158(engine27158)|t=[4,12) "器⑵③邻是氿.齐"|f=[4,15) "器⑵③邻是氿.齐傘寺)"|digits_t=7230497(None:) digits_f=723049734(Exact:723049734)|extra="傘寺)" cats={"ASCII": 1, "CORE/SUPP": 2} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-1|行42142(engine42142)|t=[7,15) "亻尔〔衫逝⑧⑻斯"|f=[0,15) "liu磷〵弍〝亻尔〔衫逝⑧⑻斯"|digits_t=23884(None:) digits_f=60223884(RepairMissing:602234884)|extra="liu磷〵弍〝" cats={"ASCII": 3, "CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=true
anchor_zhengpai|B2a|B2-1|行54704(engine54704)|t=[27,38) "⑻务ling玖#⒊=瘤"|f=[24,40) "迩邻\"⑻务ling玖#⒊=瘤诌麇"|digits_t=850936(None:) digits_f=20850936(RepairMissing:208509369)|extra="迩邻\"诌麇" cats={"ASCII": 1, "CORE/SUPP": 3, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-1|行55957(engine55957)|t=[33,42) "焐霖⒐〈衤〟三轳⑨"|f=[24,42) "贰lKaing罢〝焐霖⒐〈衤〟三轳⑨"|digits_t=509369(None:) digits_f=28509369(RepairMissing:208509369)|extra="贰lKaing罢〝" cats={"ASCII": 6, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=true
anchor_zhengpai|B2a|B2-1|行65825(engine65825)|t=[13,21) "盈〚⊙亦柒咝 吴"|f=[13,32) "盈〚⊙亦柒咝 吴诌（四）>[ ~鸠捌Y"|digits_t=101745(None:) digits_f=101745498(RepairSame:101749498)|extra="诌（四）>[ ~鸠捌Y" cats={"ASCII": 5, "CORE/SUPP": 3, "normalCJK": 1, "符号": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-1|行71573(engine71573)|t=[12,22) "零亿妻师屋⒐（四）镹"|f=[9,24) "囷盈\"零亿妻师屋⒐（四）镹\"捌"|digits_t=1745949(None:) digits_f=117459498(RepairSame:917459498)|extra="囷盈\"\"捌" cats={"ASCII": 2, "CORE/SUPP": 3} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-1|行85497(engine85497)|t=[11,20) "箘洱⊙拔  无〇玖"|f=[11,23) "箘洱⊙拔  无〇玖傘镏揪"|digits_t=20859(None:) digits_f=20859369(RepairMissing:208509369)|extra="傘镏揪" cats={"CORE/SUPP": 3} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-1|行92808(engine92808)|t=[2,12) "0霓S〨爾珊龄飼⑼?"|f=[6,17) "爾珊龄飼⑼?〝〚七③事"|digits_t=0823049(None:) digits_f=23049734(RepairMissing:723049734)|extra="〝〚七③事" cats={"CORE/SUPP": 2, "符号": 3} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-1|行17037(engine17037)|t=[4,14) "洱久⊙呜傘⒏（七-）"|f=[4,19) "洱久⊙呜傘⒏（七-）艺〕鏾宭弃"|digits_t=2905387(None:) digits_f=2905387137(Subseq:290538713)|extra="艺〕鏾宭弃" cats={"CORE/SUPP": 4, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-1|行20485(engine20485)|t=[50,60) "紦焐司鹨扒祁企灵*/"|f=[48,61) "气淋紦焐司鹨扒祁企灵*/梦"|digits_t=85468770(None:) digits_f=7085468770(Subseq:708546877)|extra="气淋梦" cats={"CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-1|行24602(engine24602)|t=[10,19) "〨玐〢澪〇思霖伍〠"|f=[2,18) "瘤八（九） 〉焐〨玐〢澪〇思霖伍"|digits_t=8820405(None:) digits_f=68958820405(Subseq:689580405)|extra="瘤八（九） 〉焐" cats={"ASCII": 1, "CORE/SUPP": 4, "符号": 3} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-1|行43297(engine43297)|t=[7,28) "?铃|（一）8}起泗（五）氿死韭玐羣月票~"|f=[6,24) "翼?铃|（一）8}起泗（五）氿死韭玐"|digits_t=018749498(None:) digits_f=1018749498(Subseq:101749498)|extra="翼" cats={"CORE/SUPP": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-1|行48901(engine48901)|t=[4,12) "祁俬污*究<咝镹"|f=[1,13) "亦零异祁俬污*究<咝镹把"|digits_t=74949(None:) digits_f=11749498(RepairMissing:101749498)|extra="亦零异把" cats={"CORE/SUPP": 4} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-1|行53717(engine53717)|t=[11,20) "$〶~〥柒掺肆宭〛"|f=[3,20) "柒迩衤三邻司九」$〶~〥柒掺肆宭〛"|digits_t=5734(None:) digits_f=7230495734(Subseq:723049734)|extra="柒迩衤三邻司九」" cats={"CORE/SUPP": 7, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-1|行87931(engine87931)|t=[5,13) "（七）笼罢（五）"|f=[5,18) "（七）笼罢（五）事琉扒气漆"|digits_t=708(None:) digits_f=70846877(RepairMissing:708546877)|extra="事琉扒气漆" cats={"CORE/SUPP": 5} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-1|行94773(engine94773)|t=[4,14) "貳铃$覇呜铃@d鸠厁"|f=[3,18) " 貳铃$覇呜铃@d鸠厁琉 =玖"|digits_t=208509(None:) digits_f=20850969(RepairMissing:208509369)|extra=" 琉 =玖" cats={"ASCII": 3, "CORE/SUPP": 2} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-1|行28489(engine28489)|t=[4,16) "咝（五'）jiu⒋}玖覇"|f=[0,16) "亦零艺弃咝（五'）jiu⒋}玖覇"|digits_t=49498(None:) digits_f=11749498(RepairMissing:101749498)|extra="亦零艺弃" cats={"CORE/SUPP": 4} normalCJK=false gate1=false
```

### anchor_zhengpai · B2-2（45 条）

```
anchor_zhengpai|B2c|B2-2|行6203(engine6203)|t=[3,14) "..妻洱III另（四）"|f=[5,22) "妻洱III另（四）诌齐san事靈夢"|digits_t=7234(None:) digits_f=7234734(None:)|extra="诌齐san事靈夢" cats={"ASCII": 3, "CORE/SUPP": 2, "normalCJK": 3} normalCJK=true gate1=true
anchor_zhengpai|B2a|B2-2|行7785(engine7785)|t=[10,21) "⒉邻岜武澪就掺刘韭菱-"|f=[10,24) "⒉邻岜武澪就掺刘韭菱-梦，一"|digits_t=208509369(Exact:208509369) digits_f=2085093691(Subseq:208509369)|extra="梦，一" cats={"CORE/SUPP": 1, "normalCJK": 1, "符号": 1} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行8402(engine8402)|t=[7,22) "弍 球⑻⑸+淋⒐（[三）⑥久."|f=[10,24) "⑻⑸+淋⒐（[三）⑥久.群撩"|digits_t=28509369(RepairMissing:208509369) digits_f=8509369(None:)|extra="群撩" cats={"CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行12076(engine12076)|t=[20,30) "⒉ 灵⑧⒌霖揪珊\\溜"|f=[17,32) "群·聊⒉ 灵⑧⒌霖揪珊\\溜诌气"|digits_t=2085093(None:) digits_f=20850937(None:)|extra="群·聊诌气" cats={"CORE/SUPP": 3, "normalCJK": 1, "符号": 1} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行12786(engine12786)|t=[4,20) "...印淋伊霓罒V:究l斯就爸林"|f=[11,22) "罒V:究l斯就爸林盟I"|digits_t=1045949(None:) digits_f=459491(None:)|extra="盟I" cats={"ASCII": 1, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行14273(engine14273)|t=[12,28) "⑥〃 ,坝玖.呜（八 ）笼罒球巫"|f=[10,26) "零夢⑥〃 ,坝玖.呜（八 ）笼罒"|digits_t=68958045(RepairMissing:689580405) digits_f=6895804(None:)|extra="零夢" cats={"CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行19607(engine19607)|t=[5,15) "⒏〜叁 〇 ⒐冷奇〠"|f=[5,23) "⒏〜叁 〇 ⒐冷奇〠诌武V III裠"|digits_t=897(None:) digits_f=897553(None:)|extra="诌武V III裠" cats={"ASCII": 5, "CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=true
anchor_zhengpai|B2a|B2-2|行24184(engine24184)|t=[37,45) "d另师氿旗③斯^"|f=[29,45) "就令蒙气:二B傘d另师氿旗③斯^"|digits_t=49734(None:) digits_f=9072349734(None:)|extra="就令蒙气:二B傘" cats={"ASCII": 2, "CORE/SUPP": 5, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行24947(engine24947)|t=[9,21) "冷儛\\③紦( 鳍亦`氵."|f=[4,20) ".. 鸸诌冷儛\\③紦( 鳍亦`氵"|digits_t=3871(None:) digits_f=23871(None:)|extra=".. 鸸诌" cats={"ASCII": 3, "CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行25266(engine25266)|t=[0,8) "（八）⑶霖镹〇旗"|f=[0,15) "（八）⑶霖镹〇旗\" 鸠儛吧群撩"|digits_t=83097(None:) digits_f=8309798(None:)|extra="\" 鸠儛吧群撩" cats={"ASCII": 2, "CORE/SUPP": 4, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行32373(engine32373)|t=[9,19) "尔玲芭（,〩五）~冥"|f=[7,18) "靈梦尔玲芭（,〩五）~"|digits_t=2089(None:) digits_f=2089(None:)|extra="靈梦" cats={"normalCJK": 2} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行33188(engine33188)|t=[12,22) "⑴陵翼霓私午究死韭疤"|f=[16,24) "私午究死韭疤绫梦"|digits_t=11459498(None:) digits_f=459498(None:)|extra="绫梦" cats={"normalCJK": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行35336(engine35336)|t=[13,23) "二 韭玲呜珊紦⑦意⑶"|f=[10,23) "就群撩二 韭玲呜珊紦⑦意⑶"|digits_t=290538713(Exact:290538713) digits_f=9290538713(Subseq:290538713)|extra="就群撩" cats={"CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行36096(engine36096)|t=[37,47) "（一）令1VII师污"|f=[37,58) "（一）令1VII师污\"韭司IX/+玐菱-梦"|digits_t=101524(None:) digits_f=1015249498(None:)|extra="\"韭司IX/+玐菱-梦" cats={"ASCII": 6, "CORE/SUPP": 3, "normalCJK": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行36096(engine36096)|t=[48,57) "韭司IX/+玐菱-"|f=[37,58) "（一）令1VII师污\"韭司IX/+玐菱-梦"|digits_t=9498(None:) digits_f=1015249498(None:)|extra="（一）令1VII师污\"梦" cats={"ASCII": 5, "CORE/SUPP": 4, "normalCJK": 1, "符号": 2} normalCJK=true gate1=true
anchor_zhengpai|B2a|B2-2|行38276(engine38276)|t=[10,20) "易貳铃⑶亻尔林漆四扒"|f=[7,20) "菱-梦易貳铃⑶亻尔林漆四扒"|digits_t=12032748(RepairMissing:120320748) digits_f=12032748(RepairMissing:120320748)|extra="菱-梦" cats={"ASCII": 1, "normalCJK": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行39954(engine39954)|t=[25,39) "VI⊙児（二）伞斯 拔紦师思"|f=[20,39) "群〵 〆撩VI⊙児（二）伞斯 拔紦师思"|digits_t=5102248844(None:) digits_f=5102248844(None:)|extra="群〵 〆撩" cats={"ASCII": 1, "CORE/SUPP": 1, "normalCJK": 1, "符号": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行42277(engine42277)|t=[25,34) "〳私⒐棋叄是玲〔."|f=[16,35) "就⑦》⑵=散⊙#〝〳私⒐棋叄是玲〔.梦"|digits_t=497340(None:) digits_f=9720497340(None:)|extra="就⑦》⑵=散⊙#〝梦" cats={"ASCII": 2, "CORE/SUPP": 2, "normalCJK": 1, "符号": 5} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行46880(engine46880)|t=[94,105) "武伊VII罢岜龄⒎刘盈"|f=[91,105) "菱-梦武伊VII罢岜龄⒎刘盈"|digits_t=552880761(None:) digits_f=552880761(None:)|extra="菱-梦" cats={"ASCII": 1, "normalCJK": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行52714(engine52714)|t=[40,48) "零⑷鸠泣三斯灵*"|f=[36,49) "弃II傘零⑷鸠泣三斯灵*梦"|digits_t=49340(None:) digits_f=72349340(None:)|extra="弃II傘梦" cats={"ASCII": 2, "CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行54941(engine54941)|t=[11,24) "e〕r⊙IICI尔零⑺事⒏"|f=[7,26) "壹々7〞e〕r⊙IICI尔零⑺事⒏靈梦"|digits_t=012748(None:) digits_f=17012748(None:)|extra="壹々7〞靈梦" cats={"ASCII": 1, "CORE/SUPP": 1, "normalCJK": 2, "符号": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行60662(engine60662)|t=[16,28) "依O引弃⑷洽⒐ Ik V"|f=[14,32) "群撩依O引弃⑷洽⒐ Ik V诌捌N$"|digits_t=74795(None:) digits_f=747958(None:)|extra="群撩诌捌N$" cats={"ASCII": 2, "CORE/SUPP": 2, "normalCJK": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行62259(engine62259)|t=[8,22) "澪I〇I弍 散 ⒋〽坝`爸事"|f=[3,22) "零%夢镏〞澪I〇I弍 散 ⒋〽坝`爸事"|digits_t=0112484(None:) digits_f=60112484(None:)|extra="零%夢镏〞" cats={"ASCII": 1, "CORE/SUPP": 2, "normalCJK": 1, "符号": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行72975(engine72975)|t=[13,24) "ba〳〨陕溜氿〇（七）"|f=[13,33) "ba〳〨陕溜氿〇（七）』揪儛VIII麇』"|digits_t=88397(None:) digits_f=88397953(None:)|extra="』揪儛VIII麇』" cats={"ASCII": 4, "CORE/SUPP": 3, "符号": 2} normalCJK=false gate1=true
anchor_zhengpai|B2a|B2-2|行74168(engine74168)|t=[12,23) "】&死〛;VI罢qi崎"|f=[6,25) "妻〘铃扒物「】&死〛;VI罢qi崎靈梦"|digits_t=45187(None:) digits_f=708545187(None:)|extra="妻〘铃扒物「靈梦" cats={"CORE/SUPP": 4, "normalCJK": 2, "符号": 2} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行77310(engine77310)|t=[0,10) "I零异霓是午韭思玖捌"|f=[4,12) "是午韭思玖捌靈梦"|digits_t=11459498(None:) digits_f=459498(None:)|extra="靈梦" cats={"normalCJK": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行79719(engine79719)|t=[12,22) "紦叄玲⑨林祁久巫ba"|f=[8,22) "是灵,猛紦叄玲⑨林祁久巫ba"|digits_t=83097958(RepairMissing:830907958) digits_f=4083097958(None:)|extra="是灵,猛" cats={"ASCII": 1, "CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行81268(engine81268)|t=[8,16) "囷亿II〥陵_】"|f=[8,27) "囷亿II〥陵_】』散貳]〹林柒:肆〘⒏"|digits_t=125(None:) digits_f=1252748(None:)|extra="』散貳]〹林柒:肆〘⒏" cats={"ASCII": 2, "CORE/SUPP": 4, "normalCJK": 1, "符号": 4} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行82148(engine82148)|t=[6,14) "〴羣锍芭酒呜〳⑻"|f=[8,19) "锍芭酒呜〳⑻〝霖咝冷⑤"|digits_t=8958(None:) digits_f=8958045(None:)|extra="〝霖咝冷⑤" cats={"CORE/SUPP": 2, "normalCJK": 1, "符号": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行82445(engine82445)|t=[4,15) "熘捌究⑸把零事另无玲."|f=[3,17) " 熘捌究⑸把零事另无玲. 梦"|digits_t=68958450(None:) digits_f=68958450(None:)|extra="  梦" cats={"ASCII": 2, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行83380(engine83380)|t=[9,20) "熘⒏玖巫⒏铃丝  淋伍"|f=[5,20) " 灵*梦熘⒏玖巫⒏铃丝  淋伍"|digits_t=689580405(Exact:689580405) digits_f=0689580405(Subseq:689580405)|extra=" 灵*梦" cats={"ASCII": 2, "CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行85661(engine85661)|t=[0,10) "棋尔叄磷四氿齐⒊Y寺"|f=[0,15) "棋尔叄磷四氿齐⒊Y寺群撩\u{3000}\u{3000}一"|digits_t=723049734(Exact:723049734) digits_f=7230497341(Subseq:723049734)|extra="群撩\u{3000}\u{3000}一" cats={"CORE/SUPP": 2, "normalCJK": 1, "符号": 2} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行91807(engine91807)|t=[15,27) "霓霖爸吴〓司刘〒八泣起〣"|f=[16,29) "霖爸吴〓司刘〒八泣起〣靈梦"|digits_t=0546873(None:) digits_f=0546873(None:)|extra="靈梦" cats={"normalCJK": 2} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行94619(engine94619)|t=[17,31) "⑸yi霓VIII⑧另棋陆 壹"|f=[21,34) "VIII⑧另棋陆 壹绫梦无"|digits_t=51538761(None:) digits_f=5387615(None:)|extra="绫梦无" cats={"CORE/SUPP": 1, "normalCJK": 2} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行14526(engine14526)|t=[7,15) "b吆漆司务jiu"|f=[1,20) "玲.梦 亦另b吆漆司务jiu斯揪 ^虾"|digits_t=17459(None:) digits_f=011745949(None:)|extra="玲.梦 亦另斯揪 ^虾" cats={"ASCII": 4, "CORE/SUPP": 6, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行45465(engine45465)|t=[10,24) "熘*零⑵児\\傘事岜VIII飼"|f=[6,24) "事\"零夢熘*零⑵児\\傘事岜VIII飼"|digits_t=622348534(None:) digits_f=4622348534(None:)|extra="事\"零夢" cats={"ASCII": 1, "CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行51949(engine51949)|t=[24,32) "邻引泣思伍V久俬"|f=[23,37) "衣邻引泣思伍V久俬韭坝令蒙一"|digits_t=045594(None:) digits_f=0455949801(None:)|extra="衣韭坝令蒙一" cats={"CORE/SUPP": 5, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2c|B2-2|行55382(engine55382)|t=[4,13) "羣陸紦久（五x?."|f=[5,20) "陸紦久（五x?. 4）疤_冷寺"|digits_t=6890(None:) digits_f=6890484(None:)|extra=" 4）疤_冷寺" cats={"ASCII": 3, "CORE/SUPP": 2, "normalCJK": 1, "符号": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行60579(engine60579)|t=[29,40) "侕〇爸巫磷~玖（三）陸"|f=[27,41) "灵猛侕〇爸巫磷~玖（三）陸疚"|digits_t=250936(None:) digits_f=02509360(None:)|extra="灵猛疚" cats={"CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行70011(engine70011)|t=[32,41) "罒刘罢（七）气灵*"|f=[28,42) "妻陵把吴罒刘罢（七）气灵*梦"|digits_t=468770(None:) digits_f=785468770(None:)|extra="妻陵把吴梦" cats={"CORE/SUPP": 4, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行79185(engine79185)|t=[27,36) "玖肆久〢〹（八）^"|f=[15,36) "零梦yi〕零医〤祁事邬〉玖肆久〢〹（八）^"|digits_t=94928(None:) digits_f=11474594928(None:)|extra="零梦yi〕零医〤祁事邬〉" cats={"ASCII": 2, "CORE/SUPP": 6, "normalCJK": 1, "符号": 3} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行88913(engine88913)|t=[15,26) "）零拔+物淋诌F删遛玖"|f=[10,26) "铃萌（ 二）零拔+物淋诌F删遛玖"|digits_t=850369(None:) digits_f=02850369(None:)|extra="铃萌（ 二" cats={"ASCII": 1, "CORE/SUPP": 2, "normalCJK": 1, "符号": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行89594(engine89594)|t=[8,19) "@丝6!$焐玖飼韭W紦"|f=[4,19) "衣冷翼弃@丝6!$焐玖飼韭W紦"|digits_t=4659498(None:) digits_f=174659498(None:)|extra="衣冷翼弃" cats={"CORE/SUPP": 3, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行22018(engine22018)|t=[60,68) "⑵陕 l ing"|f=[58,74) " 起⑵陕 l ing逝诌齐三丝是"|digits_t=23(None:) digits_f=7237344(None:)|extra=" 起逝诌齐三丝是" cats={"ASCII": 1, "CORE/SUPP": 6, "normalCJK": 1} normalCJK=true gate1=false
anchor_zhengpai|B2a|B2-2|行84427(engine84427)|t=[16,26) "〦引旗疤爸陵妻「瘤>"|f=[15,29) "巫〦引旗疤爸陵妻「瘤>艺引起"|digits_t=67876(None:) digits_f=56787617(None:)|extra="巫艺引起" cats={"CORE/SUPP": 3, "normalCJK": 1} normalCJK=true gate1=false
```

### anchor_zhengpai · B2-3（55 条）

```
anchor_zhengpai|B2a|B2-3|行4583(engine4583)|t=[30,39) "捂依 〩【奇罢⒏O"|f=[30,45) "捂依 〩【奇罢⒏O〞气镏〜 易"|digits_t=9788(None:) digits_f=9788761(None:)|extra="〞气镏〜 易" cats={"ASCII": 1, "CORE/SUPP": 3, "符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行5280(engine5280)|t=[2,11) "拔彡铃揪冥⒎_韭邬"|f=[7,17) "⒎_韭邬 \"紦\u{3000}“死"|digits_t=8309795(None:) digits_f=79584(None:)|extra=" \"紦\u{3000}“死" cats={"ASCII": 2, "CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行14368(engine14368)|t=[4,17) "~♪《依贰邻T伞⒉笼旗飼芭"|f=[6,18) "《依贰邻T伞⒉笼旗飼芭 "|digits_t=2020748(None:) digits_f=2020748(None:)|extra=" " cats={"ASCII": 1} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行18580(engine18580)|t=[3,16) "e霓另爸;  焐似`轳〩岜"|f=[5,18) "另爸;  焐似`轳〩岜 』"|digits_t=54698(None:) digits_f=54698(None:)|extra=" 』" cats={"ASCII": 1, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行20827(engine20827)|t=[28,37) "ng〔鸠磷⒎⑨屋虾"|f=[23,37) "扒叁li〝ng〔鸠磷⒎⑨屋虾"|digits_t=90795(None:) digits_f=890795(None:)|extra="扒叁li〝" cats={"ASCII": 2, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行25970(engine25970)|t=[6,19) "覇掺邻久⊙齐咎VVI&II"|f=[1,19) "~群(·聊覇掺邻久⊙齐咎VVI&II"|digits_t=83090795512(None:) digits_f=83090795512(None:)|extra="~群(·聊" cats={"ASCII": 2, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行27634(engine27634)|t=[12,20) "二淋《⑧五龄⑼衤"|f=[12,27) "二淋《⑧五龄⑼衤〝[三〼鹨韭似"|digits_t=20809(None:) digits_f=208093694(None:)|extra="〝[三〼鹨韭似" cats={"ASCII": 1, "CORE/SUPP": 4, "符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行28251(engine28251)|t=[17,28) "〲〇〨児倭⒊四捌v巴思"|f=[14,28) "VI\"〲〇〨児倭⒊四捌v巴思"|digits_t=82348584(None:) digits_f=5182348584(None:)|extra="VI\"" cats={"ASCII": 3} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行29832(engine29832)|t=[1,13) "引〶〧〘〇;①起泗吾镹事"|f=[7,18) "①起泗吾镹事』[ 韭⒏"|digits_t=717494(None:) digits_f=1749498(None:)|extra="』[ 韭⒏" cats={"ASCII": 2, "CORE/SUPP": 1, "符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行34218(engine34218)|t=[5,17) "〖疑球易〥琦〧逝wu疚四"|f=[8,20) "易〥琦〧逝wu疚四「韭爸"|digits_t=11577504(None:) digits_f=15775049(None:)|extra="「韭爸" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行34884(engine34884)|t=[4,13) "流玲爾鸸衫思捌⒏肆"|f=[4,16) "流玲爾鸸衫思捌⒏肆群·聊"|digits_t=602234884(Exact:602234884) digits_f=602234884(Exact:602234884)|extra="群·聊" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行39652(engine39652)|t=[29,38) "翼洱溜删弍ling"|f=[29,42) "翼洱溜删弍ling」崎思捌"|digits_t=12320(None:) digits_f=1232048(None:)|extra="」崎思捌" cats={"CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行40997(engine40997)|t=[14,28) "就是溜ling倭②衤,<三似"|f=[16,32) "溜ling倭②衤,<三似\"扒芭思"|digits_t=940234(None:) digits_f=0234884(None:)|extra="\"扒芭思" cats={"ASCII": 1, "CORE/SUPP": 3} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行41298(engine41298)|t=[9,22) "硫〇⒉栮掺泗扒〔`拔思 〳"|f=[5,21) " 囷『 硫〇⒉栮掺泗扒〔`拔思 "|digits_t=62234884(RepairMissing:602234884) digits_f=62234884(RepairMissing:602234884)|extra=" 囷『 " cats={"ASCII": 2, "CORE/SUPP": 1, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行41628(engine41628)|t=[15,23) "龄〈⑼霖企蹴儛罢"|f=[10,27) "b^a陕、龄〈⑼霖企蹴儛罢群_·聊"|digits_t=09078(None:) digits_f=309078(None:)|extra="b^a陕、群_·聊" cats={"ASCII": 4, "CORE/SUPP": 3, "符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行41709(engine41709)|t=[5,17) "刘球陾〉②⑶〢逝巴〺八逝"|f=[7,18) "陾〉②⑶〢逝巴〺八逝「"|digits_t=623288(None:) digits_f=23288(None:)|extra="「" cats={"符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行43692(engine43692)|t=[28,36) "韭溜鳍⒐巫⑧〴磷"|f=[23,36) "ba删另、韭溜鳍⒐巫⑧〴磷"|digits_t=979580(None:) digits_f=83979580(None:)|extra="ba删另、" cats={"ASCII": 2, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行46277(engine46277)|t=[22,38) "贰倭衫是 + 岜〕〦扒肆q〸u〛"|f=[18,35) "鹨澪〝'贰倭衫是 + 岜〕〦扒肆q"|digits_t=2348684(None:) digits_f=602348684(None:)|extra="鹨澪〝'" cats={"ASCII": 1, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行46406(engine46406)|t=[3,18) "i令虾〓（五=）肆瘤巴棋〄弃〃"|f=[0,26) "q^『i令虾〓（五=）肆瘤巴棋〄弃〃\u{3000}\u{3000}“是...是"|digits_t=1046877(None:) digits_f=104687744(None:)|extra="q^『\u{3000}\u{3000}“是...是" cats={"ASCII": 5, "CORE/SUPP": 2, "符号": 4} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行48944(engine48944)|t=[17,31) "起尔山笼<泗-jiu祁彡俬z"|f=[13,31) "群D·聊起尔山笼<泗-jiu祁彡俬z"|digits_t=723049734(Exact:723049734) digits_f=723049734(Exact:723049734)|extra="群D·聊" cats={"ASCII": 1, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行51025(engine51025)|t=[9,19) "崎 弍san〇飼⑨企"|f=[9,22) "崎 弍san〇飼⑨企」山⑷"|digits_t=23497(None:) digits_f=2349734(None:)|extra="」山⑷" cats={"CORE/SUPP": 1, "符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行51950(engine51950)|t=[4,15) "艺另I漆IV儛就泗揪爸"|f=[1,15) "群·聊艺另I漆IV儛就泗揪爸"|digits_t=1174949(None:) digits_f=1174949(None:)|extra="群·聊" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行53531(engine53531)|t=[27,38) "〥鷗〨w丝硫⒏〽 七琦"|f=[21,38) "漆  O玐』〥鷗〨w丝硫⒏〽 七琦"|digits_t=5846877(None:) digits_f=785846877(None:)|extra="漆  O玐』" cats={"ASCII": 3, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行53857(engine53857)|t=[6,24) "峮流⒏揪⑸（`+八{）淋司冥〄洽〻是"|f=[4,19) "〖」峮流⒏揪⑸（`+八{）淋司"|digits_t=6895804724(None:) digits_f=6895804(None:)|extra="〖」" cats={"符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行54273(engine54273)|t=[27,37) "扒⒌灵⒐陕翏ji(u"|f=[23,35) "二陵~'扒⒌灵⒐陕翏ji"|digits_t=85093(None:) digits_f=285093(None:)|extra="二陵~'" cats={"ASCII": 2, "CORE/SUPP": 2} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行55686(engine55686)|t=[1,20) "（二）冥覇〵污邻〧⑨〒删〹六（九〛）裙"|f=[5,21) "覇〵污邻〧⑨〒删〹六（九〛）裙聊"|digits_t=2807939(None:) digits_f=807939(None:)|extra="聊" cats={"CORE/SUPP": 1} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行57533(engine57533)|t=[42,57) "⑥ba韭务\\扒]〇〈司〇w〴u"|f=[40,53) "〈『⑥ba韭务\\扒]〇〈司"|digits_t=689584(None:) digits_f=689584(None:)|extra="〈『" cats={"符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行58335(engine58335)|t=[11,20) "轳淋②陾⒊④罢芭是"|f=[5,20) "是...？”轳淋②陾⒊④罢芭是"|digits_t=60234884(RepairMissing:602234884) digits_f=460234884(None:)|extra="是...？”" cats={"ASCII": 3, "CORE/SUPP": 1, "符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行61622(engine61622)|t=[19,28) "⑺⒏扒O琦留yi似"|f=[15,28) "吴{I\"⑺⒏扒O琦留yi似"|digits_t=7887614(None:) digits_f=517887614(None:)|extra="吴{I\"" cats={"ASCII": 3, "CORE/SUPP": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行65446(engine65446)|t=[5,14) "是翏岜⒐⒌扒〇（四"|f=[5,19) "是翏岜⒐⒌扒〇（四\"）O五君"|digits_t=489584(None:) digits_f=489584(None:)|extra="\"）O五君" cats={"ASCII": 2, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行68268(engine68268)|t=[34,46) "裠玐衤三球揪溜旗玖=⑸把"|f=[39,48) "揪溜旗玖=⑸把，是"|digits_t=8397958(None:) digits_f=979584(None:)|extra="，是" cats={"CORE/SUPP": 1, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行68504(engine68504)|t=[17,28) "〳儛陵jiu〉掺⑹IX"|f=[8,30) "（二）灵（八〇）。〳儛陵jiu〉掺⑹IX？”"|digits_t=9369(None:) digits_f=2089369(None:)|extra="（二）灵（八〇）。？”" cats={"CORE/SUPP": 3, "符号": 8} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行72995(engine72995)|t=[20,30) "〇咎〇柒*[疚物⑻羣"|f=[17,29) "扒@傘〇咎〇柒*[疚物⑻"|digits_t=97058(None:) digits_f=8397058(None:)|extra="扒@傘" cats={"ASCII": 1, "CORE/SUPP": 2} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行81268(engine81268)|t=[17,27) "散貳]〹林柒:肆〘⒏"|f=[8,27) "囷亿II〥陵_】』散貳]〹林柒:肆〘⒏"|digits_t=2748(None:) digits_f=1252748(None:)|extra="囷亿II〥陵_】』" cats={"ASCII": 3, "CORE/SUPP": 3, "符号": 3} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行82295(engine82295)|t=[11,23) "o⒏厁\u{3000}OY⑨淋 〾弃揪"|f=[11,29) "o⒏厁\u{3000}OY⑨淋 〾弃揪「〼「吾扒无"|digits_t=89079(None:) digits_f=8907985(None:)|extra="「〼「吾扒无" cats={"CORE/SUPP": 3, "符号": 3} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行85099(engine85099)|t=[11,24) "器r霖7覇（五）罒⑹把琦祁"|f=[6,24) "群 ·聊 器r霖7覇（五）罒⑹把琦祁"|digits_t=707846877(None:) digits_f=707846877(None:)|extra="群 ·聊 " cats={"ASCII": 2, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行87321(engine87321)|t=[6,21) "）l i ng氵侕^淋七斯把{"|f=[0,21) "yi （二\"）l i ng氵侕^淋七斯把{"|digits_t=120748(None:) digits_f=12120748(None:)|extra="yi （二\"" cats={"ASCII": 4, "CORE/SUPP": 1, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行88634(engine88634)|t=[16,27) "⑵jiu铃舞珊爸弃尹删"|f=[16,30) "⑵jiu铃舞珊爸弃尹删群·聊"|digits_t=290373(None:) digits_f=290373(None:)|extra="群·聊" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行89689(engine89689)|t=[10,21) "企陵⑻五.IV柳⑧⑺妻"|f=[7,21) "&裙聊企陵⑻五.IV柳⑧⑺妻"|digits_t=784877(None:) digits_f=784877(None:)|extra="&裙聊" cats={"ASCII": 1, "CORE/SUPP": 2} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行89938(engine89938)|t=[14,28) "er（九）令午~珊紦⒎!易珊"|f=[9,29) "呜.峮〗。er（九）令午~珊紦⒎!易珊『"|digits_t=290538713(Exact:290538713) digits_f=5290538713(Subseq:290538713)|extra="呜.峮〗。『" cats={"ASCII": 1, "CORE/SUPP": 2, "符号": 3} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行11655(engine11655)|t=[7,16) "锍疤⑼〃焐拔〢邻〤"|f=[7,20) "锍疤⑼〃焐拔〢邻〤寺铃焐灵"|digits_t=8958204(None:) digits_f=89582044050(None:)|extra="寺铃焐灵" cats={"CORE/SUPP": 4} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行23560(engine23560)|t=[8,17) "邻-梦泣澪捌（五）"|f=[11,22) "泣澪捌（五）师榴把七齐"|digits_t=008(None:) digits_f=084877(None:)|extra="师榴把七齐" cats={"CORE/SUPP": 5} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行26023(engine26023)|t=[29,38) "⑺I8*II斯~~"|f=[21,38) "气陾伞〇9寺韭 ⑺I8*II斯~~"|digits_t=71824(None:) digits_f=794971824(None:)|extra="气陾伞〇9寺韭 " cats={"ASCII": 2, "CORE/SUPP": 5, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行39223(engine39223)|t=[23,31) "i〢⊙引起④五镹"|f=[21,34) "y i〢⊙引起④五镹思揪扒"|digits_t=120749(None:) digits_f=120749498(None:)|extra="y 思揪扒" cats={"ASCII": 2, "CORE/SUPP": 3} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行41623(engine41623)|t=[29,38) "磷爾F倭珊事芭吧n"|f=[27,39) "六 磷爾F倭珊事芭吧n逝"|digits_t=023488(None:) digits_f=023488(None:)|extra="六 逝" cats={"ASCII": 1, "CORE/SUPP": 2} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行48010(engine48010)|t=[12,30) "（九:）零8邬;〄叄捌霓$（一）衫羣"|f=[11,23) "尔（九:）零8邬;〄叄捌"|digits_t=9853813(None:) digits_f=298538(None:)|extra="尔" cats={"CORE/SUPP": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行49355(engine49355)|t=[4,12) "翏淋鸸洱叄（四）"|f=[4,15) "翏淋鸸洱叄（四）罢虾似"|digits_t=02234(None:) digits_f=0223484(None:)|extra="罢虾似" cats={"CORE/SUPP": 3} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行52470(engine52470)|t=[5,13) "〚舞是溜覇柒气〻"|f=[1,16) "企玲虾〇〚舞是溜覇柒气〻\u{3000}PS"|digits_t=48772(None:) digits_f=7048772(None:)|extra="企玲虾〇\u{3000}PS" cats={"ASCII": 2, "CORE/SUPP": 3, "符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行53572(engine53572)|t=[3,13) "侕冥虾屋〵林咎陕锍〖"|f=[5,14) "虾屋〵林咎陕锍〖就"|digits_t=2593(None:) digits_f=5939(None:)|extra="就" cats={"CORE/SUPP": 1} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行60094(engine60094)|t=[6,16) "箘紦珊冥⒐龄柒镹污玐"|f=[10,18) "⒐龄柒镹污玐流逝"|digits_t=8390798(None:) digits_f=907986(None:)|extra="流逝" cats={"CORE/SUPP": 2} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行80371(engine80371)|t=[29,37) "*梦⒍铃亻尔;〖"|f=[28,50) "灵*梦⒍铃亻尔;〖〕二厁⒋々〧芭吧（0N四）"|digits_t=602(None:) digits_f=06022478804(None:)|extra="灵〕二厁⒋々〧芭吧（0N四）" cats={"ASCII": 2, "CORE/SUPP": 6, "符号": 6} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行81941(engine81941)|t=[4,12) "贰(（二）氵私覇"|f=[2,14) "留陵贰(（二）氵私覇芭思"|digits_t=2248(None:) digits_f=6224884(None:)|extra="留陵芭思" cats={"CORE/SUPP": 4} normalCJK=false gate1=false
anchor_zhengpai|B2c|B2-3|行33237(engine33237)|t=[10,19) "〽迩IX〇捂〱、〆"|f=[11,25) "迩IX〇捂〱、〆散爸漆'亦⑶"|digits_t=29(None:) digits_f=29713(None:)|extra="散爸漆'亦⑶" cats={"ASCII": 1, "CORE/SUPP": 4, "符号": 1} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行33268(engine33268)|t=[18,32) "）零侕II珊〞⒋VIII疤⑷"|f=[13,32) "裙聊（六「）零侕II珊〞⒋VIII疤⑷"|digits_t=22345384(None:) digits_f=22345384(None:)|extra="裙聊（六「" cats={"CORE/SUPP": 3, "符号": 2} normalCJK=false gate1=false
anchor_zhengpai|B2a|B2-3|行52330(engine52330)|t=[8,20) "罒伍（九） 〥IVjiu"|f=[5,21) "】盈妻罒伍（九） 〥IVjiu芭"|digits_t=4595159(None:) digits_f=1745951598(None:)|extra="】盈妻芭" cats={"CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
```

### mixed_zaogao · B2-1（17 条）

```
mixed_zaogao|B2a|B2-1|行43204(engine43204)|t=[3,12) "越漪弍意⑶午弃鸠琉"|f=[3,15) "越漪弍意⑶午弃鸠琉傘⑵异"|digits_t=2135796(None:) digits_f=2135796321(Subseq:213579632)|extra="傘⑵异" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-1|行977(engine977)|t=[15,24) "似气（〜四）呜镏〦"|f=[9,23) "盈冷起〶把「似气（〜四）呜镏"|digits_t=474566(None:) digits_f=17847456(RepairMissing:107847456)|extra="盈冷起〶把「" cats={"CORE/SUPP": 3, "normalCJK": 1, "符号": 2} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-1|行6111(engine6111)|t=[5,13) "艺铃qi⒏〵寺祁"|f=[5,25) "艺铃qi⒏〵寺祁」》L死⑸liu麇〱l舞"|digits_t=107847(None:) digits_f=107847456(Exact:107847456)|extra="」》L死⑸liu麇〱l舞" cats={"ASCII": 5, "CORE/SUPP": 3, "符号": 4} normalCJK=false gate1=true
mixed_zaogao|B2a|B2-1|行6111(engine6111)|t=[14,25) "》L死⑸liu麇〱l舞"|f=[5,25) "艺铃qi⒏〵寺祁」》L死⑸liu麇〱l舞"|digits_t=456(None:) digits_f=107847456(Exact:107847456)|extra="艺铃qi⒏〵寺祁」" cats={"ASCII": 2, "CORE/SUPP": 4, "符号": 3} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-1|行6337(engine6337)|t=[1,11) "（<一）霖亦棋si捂"|f=[1,17) "（<一）霖亦棋si捂诌似IX\\8"|digits_t=10174(None:) digits_f=10174498(RepairMissing:101749498)|extra="诌似IX\\8" cats={"ASCII": 4, "CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-1|行12224(engine12224)|t=[8,16) "yi澪_器紦思漆"|f=[8,21) "yi澪_器紦思漆〞咝.务留"|digits_t=107847(None:) digits_f=107847456(Exact:107847456)|extra="〞咝.务留" cats={"ASCII": 1, "CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-1|行12678(engine12678)|t=[6,15) "起er衫〜龄寺ji"|f=[6,24) "起er衫〜龄寺ji。u 〒〔气彡〓似"|digits_t=72304(None:) digits_f=72304734(RepairMissing:723049734)|extra="。u 〒〔气彡〓似" cats={"ASCII": 2, "CORE/SUPP": 3, "符号": 4} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-1|行13851(engine13851)|t=[24,36) "qi9liu彡倭y/u*"|f=[17,39) "亻尔I⑶V〛「qi9liu彡倭y/u*e-已"|digits_t=7963(None:) digits_f=213579631(RepairSame:213579632)|extra="亻尔I⑶V〛「e-已" cats={"ASCII": 4, "CORE/SUPP": 3, "符号": 3} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-1|行24142(engine24142)|t=[6,21) "一 爾ling（  二）鸸&艺"|f=[6,26) "一 爾ling（  二）鸸&艺傘铃覇⒉*"|digits_t=120221(None:) digits_f=1202213082(Subseq:202213082)|extra="傘铃覇⒉*" cats={"ASCII": 1, "CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-1|行24354(engine24354)|t=[9,19) "贰（一）(鏾武⑦玖溜"|f=[9,23) "贰（一）(鏾武⑦玖溜傘侕！”"|digits_t=213579(None:) digits_f=21357932(RepairMissing:213579632)|extra="傘侕！”" cats={"CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-1|行37796(engine37796)|t=[1,10) "〺〠迩⑨⑺鹨玖〺医"|f=[3,14) "迩⑨⑺鹨玖〺医傘爸刘\\"|digits_t=297691(None:) digits_f=29769136(RepairMissing:297691386)|extra="傘爸刘\\" cats={"ASCII": 1, "CORE/SUPP": 3} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-1|行42989(engine42989)|t=[12,21) "盈 妻留艺 彡⒉爾"|f=[11,26) " 盈 妻留艺 彡⒉爾诌U爾！”"|digits_t=1761322(None:) digits_f=17613222(RepairMissing:176132292)|extra=" 诌U爾！”" cats={"ASCII": 2, "CORE/SUPP": 1, "normalCJK": 1, "符号": 2} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-1|行48703(engine48703)|t=[6,14) "奇⒉弍si]玐⑷"|f=[1,14) "⒊思<澪\"奇⒉弍si]玐⑷"|digits_t=722484(None:) digits_f=340722484(Exact:340722484)|extra="⒊思<澪\"" cats={"ASCII": 2, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-1|行50409(engine50409)|t=[13,22) "〶〲尹淋旗紦si琦"|f=[15,26) "尹淋旗紦si琦」⑷务6"|digits_t=07847(None:) digits_f=07847456(RepairMissing:107847456)|extra="」⑷务6" cats={"ASCII": 1, "CORE/SUPP": 1, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-1|行56171(engine56171)|t=[14,24) "琦1侕ba.si⒋吧"|f=[11,24) "陸盈\"琦1侕ba.si⒋吧"|digits_t=7128448(None:) digits_f=617128448(Exact:617128448)|extra="陸盈\"" cats={"ASCII": 1, "CORE/SUPP": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-1|行18896(engine18896)|t=[28,37) "（四）（八  ）⒋"|f=[19,37) "鏾⑷陵⑦爾、洱《「（四）（八  ）⒋"|digits_t=484(None:) digits_f=34722484(RepairMissing:340722484)|extra="鏾⑷陵⑦爾、洱《「" cats={"CORE/SUPP": 4, "符号": 5} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-1|行46909(engine46909)|t=[16,28) "澪 起鸸迩（四〒 ）扒〵"|f=[13,29) "三事「澪 起鸸迩（四〒 ）扒〵似"|digits_t=072248(None:) digits_f=340722484(Exact:340722484)|extra="三事「似" cats={"CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
```

### mixed_zaogao · B2-2（28 条）

```
mixed_zaogao|B2c|B2-2|行1206(engine1206)|t=[10,23) "骑7⑵删铃似4韭VII掺师"|f=[11,26) "7⑵删铃似4韭VII掺师岄.亿"|digits_t=72304495234(None:) digits_f=723044952341(None:)|extra="岄.亿" cats={"ASCII": 1, "CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行2628(engine2628)|t=[7,21) "伞⑷龄齐（ 二 ）迩 斯巴事"|f=[3,21) "悦/〦怡伞⑷龄齐（ 二 ）迩 斯巴事"|digits_t=40722484(RepairMissing:340722484) digits_f=6140722484(None:)|extra="悦/〦怡" cats={"ASCII": 1, "CORE/SUPP": 1, "normalCJK": 1, "符号": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行6865(engine6865)|t=[13,24) "引玲吆起咝物⑨ 似9罢"|f=[12,27) " 引玲吆起咝物⑨ 似9罢岄.亿"|digits_t=017459498(RepairSame:917459498) digits_f=0174594981(None:)|extra=" 岄.亿" cats={"ASCII": 2, "CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行10200(engine10200)|t=[0,10) "叁俬令妻洱er飼疤斯"|f=[0,14) "叁俬令妻洱er飼疤斯群//撩"|digits_t=40722484(RepairMissing:340722484) digits_f=40722484(RepairMissing:340722484)|extra="群//撩" cats={"ASCII": 2, "CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行12275(engine12275)|t=[20,33) "蹴淋（六）寺榴奇ba2把."|f=[20,37) "蹴淋（六）寺榴奇ba2把.月\"-漪"|digits_t=047828(None:) digits_f=047828(None:)|extra="月\"-漪" cats={"ASCII": 2, "normalCJK": 2} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行15617(engine15617)|t=[19,29) "祁芭〰IV崎〹泗捂锍"|f=[14,31) "一〦铃。'祁芭〰IV崎〹泗捂锍单一"|digits_t=7844(None:) digits_f=16078441(None:)|extra="一〦铃。'单一" cats={"ASCII": 1, "CORE/SUPP": 3, "normalCJK": 1, "符号": 2} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行19441(engine19441)|t=[14,27) "仪⒎〵VI①（〷三〚）贰尔"|f=[14,34) "仪⒎〵VI①（〷三〚）贰尔诌（〜二）？”"|digits_t=17511322(None:) digits_f=175113222(None:)|extra="诌（〜二）？”" cats={"CORE/SUPP": 1, "normalCJK": 1, "符号": 5} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行20060(engine20060)|t=[2,12) "j⒎爾3〇咝韭琦⑶咝"|f=[2,15) "j⒎爾3〇咝韭琦⑶咝岄.亿"|digits_t=72349734(RepairMissing:723049734) digits_f=723497341(None:)|extra="岄.亿" cats={"ASCII": 1, "CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行23352(engine23352)|t=[2,15) "泣erII〩I澪师揪7掺私"|f=[2,20) "泣erII〩I澪师揪7掺私」-月\\椅"|digits_t=2191049734(None:) digits_f=2191049734(None:)|extra="」-月\\椅" cats={"ASCII": 2, "normalCJK": 2, "符号": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行26766(engine26766)|t=[6,15) "+仪>漆児陕2令⒋"|f=[5,22) "越+仪>漆児陕2令⒋诌VIQI傘事"|digits_t=1723204(None:) digits_f=17232045734(None:)|extra="越诌VIQI傘事" cats={"ASCII": 4, "CORE/SUPP": 3, "normalCJK": 1} normalCJK=true gate1=true
mixed_zaogao|B2a|B2-2|行31953(engine31953)|t=[7,15) "踆疑溜 一⑺罒巫"|f=[6,20) " 踆疑溜 一⑺罒巫诌 事⑼爸"|digits_t=11745(None:) digits_f=1174549(None:)|extra=" 诌 事⑼爸" cats={"ASCII": 2, "CORE/SUPP": 2, "normalCJK": 1, "符号": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行34505(engine34505)|t=[22,30) "韭  ⊙鹨私陆K"|f=[22,38) "韭  ⊙鹨私陆K '气捌I6I⒏"|digits_t=90646(None:) digits_f=90646781618(None:)|extra=" '气捌I6I⒏" cats={"ASCII": 5, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=true
mixed_zaogao|B2a|B2-2|行34868(engine34868)|t=[11,19) ".亿II林2児印"|f=[10,23) "岄.亿II林2児印傘令覇鸸"|digits_t=12221(None:) digits_f=122213082(None:)|extra="岄傘令覇鸸" cats={"CORE/SUPP": 4, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行37983(engine37983)|t=[9,18) "鷗崎〓就⒍〟3〳⑵"|f=[4,18) "II1〴傘鷗崎〓就⒍〟3〳⑵"|digits_t=9632(None:) digits_f=2139632(None:)|extra="II1〴傘" cats={"ASCII": 3, "CORE/SUPP": 1, "符号": 1} normalCJK=false gate1=true
mixed_zaogao|B2a|B2-2|行41076(engine41076)|t=[7,17) "⑵玖祁陆久$艺珊爸溜"|f=[4,17) "悦\"怡⑵玖祁陆久$艺珊爸溜"|digits_t=2976913(None:) digits_f=12976913(None:)|extra="悦\"怡" cats={"ASCII": 1, "CORE/SUPP": 1, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行41111(engine41111)|t=[8,19) "1器流亿（三）贰児鸠爾"|f=[5,20) "群/撩1器流亿（三）贰児鸠爾一"|digits_t=176132292(Exact:176132292) digits_f=1761322921(Subseq:176132292)|extra="群/撩一" cats={"ASCII": 1, "CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行43742(engine43742)|t=[11,28) "児8仪衫巫（七）久流*san _二"|f=[5,28) "无悦C怡  児8仪衫巫（七）久流*san _二"|digits_t=2813579632(Subseq:213579632) digits_f=512813579632(Subseq:213579632)|extra="无悦C怡  " cats={"ASCII": 3, "CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行46198(engine46198)|t=[3,12) "洱1伞⒌⑦久流叄貳"|f=[0,13) "449洱1伞⒌⑦久流叄貳 "|digits_t=21579632(RepairMissing:213579632) digits_f=44921579632(None:)|extra="449 " cats={"ASCII": 4} normalCJK=false gate1=true
mixed_zaogao|B2a|B2-2|行46825(engine46825)|t=[15,24) "栮龄二（二）⑴I,"|f=[15,32) "栮龄二（二）⑴I,\"II林捌II一"|digits_t=202211(None:) digits_f=2022112821(None:)|extra="\"II林捌II一" cats={"ASCII": 5, "CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行47417(engine47417)|t=[24,33) "医冷吆〈七〨〩斯五"|f=[24,41) "医冷吆〈七〨〩斯五诌⒋九把々qun"|digits_t=117894(None:) digits_f=117894498(None:)|extra="诌⒋九把々qun" cats={"ASCII": 3, "CORE/SUPP": 2, "normalCJK": 1, "符号": 2} normalCJK=true gate1=true
mixed_zaogao|B2a|B2-2|行48055(engine48055)|t=[15,31) "韭零li.u  似⑥柒 *覇⑵虾"|f=[5,31) "一切y/u*e-'已韭零li.u  似⑥柒 *覇⑵虾"|digits_t=946782(None:) digits_f=11946782(None:)|extra="一切y/u*e-'已" cats={"ASCII": 7, "CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行50190(engine50190)|t=[30,42) "伞寺林〒旗亻〕尔陾师拔俬"|f=[26,42) "悦/」怡伞寺林〒旗亻〕尔陾师拔俬"|digits_t=472484(None:) digits_f=1472484(None:)|extra="悦/」怡" cats={"ASCII": 1, "CORE/SUPP": 1, "normalCJK": 1, "符号": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行57100(engine57100)|t=[8,16) "衣棋榴I删2II"|f=[8,22) "衣棋榴I删2II诌倭阅-yi"|digits_t=71322(None:) digits_f=713221(None:)|extra="诌倭阅-yi" cats={"ASCII": 3, "CORE/SUPP": 1, "normalCJK": 2} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行59448(engine59448)|t=[17,28) "VI I陸玖印鏾覇留裠"|f=[13,28) "II 诌VI I陸玖印鏾覇留裠"|digits_t=511691386(None:) digits_f=2511691386(None:)|extra="II 诌" cats={"ASCII": 3, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行61678(engine61678)|t=[9,20) "〗淋气〈⑻IV泣寺V留"|f=[4,20) "-月椅依〞〗淋气〈⑻IV泣寺V留"|digits_t=0784456(None:) digits_f=0784456(None:)|extra="-月椅依〞" cats={"ASCII": 1, "CORE/SUPP": 1, "normalCJK": 2, "符号": 1} normalCJK=true gate1=false
mixed_zaogao|B2a|B2-2|行31514(engine31514)|t=[20,30) "壹溜医齐（四）捂究咝"|f=[17,32) "裙。聊壹溜医齐（四）捂究咝诌虾"|digits_t=117494(None:) digits_f=117494(None:)|extra="裙。聊诌虾" cats={"CORE/SUPP": 3, "normalCJK": 1, "符号": 1} normalCJK=true gate1=false
mixed_zaogao|B2c|B2-2|行4724(engine4724)|t=[20,28) "〵似(IX『奇叄"|f=[21,32) "似(IX『奇叄似岄.亿"|digits_t=4973(None:) digits_f=497341(None:)|extra="似岄.亿" cats={"ASCII": 1, "CORE/SUPP": 2, "normalCJK": 1} normalCJK=true gate1=false
mixed_zaogao|B2c|B2-2|行16101(engine16101)|t=[14,22) "〹y/*ue〣-"|f=[21,33) "-已轳引弃亿er爸泗私⑧"|digits_t=3(None:) digits_f=16712448(None:)|extra="已轳引弃亿er爸泗私⑧" cats={"ASCII": 2, "CORE/SUPP": 7, "normalCJK": 1, "符号": 1} normalCJK=true gate1=false
```

### mixed_zaogao · B2-3（67 条）

```
mixed_zaogao|B2a|B2-3|行7183(engine7183)|t=[5,14) "栎怡yi龄气捌死妻"|f=[5,20) "栎怡yi龄气捌死妻〝飼]]焐榴"|digits_t=1107847(None:) digits_f=110784745(None:)|extra="〝飼]]焐榴" cats={"ASCII": 2, "CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行2527(engine2527)|t=[39,52) "-（六）壹泣疑貳紦是四紦;"|f=[36,51) "越+仪-（六）壹泣疑貳紦是四紦"|digits_t=1128448(None:) digits_f=11128448(None:)|extra="越+仪" cats={"ASCII": 1, "CORE/SUPP": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行4241(engine4241)|t=[31,41) "一^另漆巴罒⑺死洽翏"|f=[31,44) "一^另漆巴罒⑺死洽翏越+仪"|digits_t=1784747(None:) digits_f=17847471(None:)|extra="越+仪" cats={"ASCII": 1, "CORE/SUPP": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行5507(engine5507)|t=[13,27) "弃児II I邻死〱韭VII3"|f=[13,33) "弃児II I邻死〱韭VII3、罒越+ 仪"|digits_t=7221049523(None:) digits_f=722104952341(None:)|extra="、罒越+ 仪" cats={"ASCII": 2, "CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行5964(engine5964)|t=[7,21) "棋 （六） 依叄\\⑵二鸠亻尔"|f=[2,21) "就吆= \"棋 （六） 依叄\\⑵二鸠亻尔"|digits_t=732292(None:) digits_f=91732292(None:)|extra="就吆= \"" cats={"ASCII": 3, "CORE/SUPP": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行6398(engine6398)|t=[2,13) "瘤1qi意児 玐私咝紦"|f=[1,15) "裠瘤1qi意児 玐私咝紦\u{3000}无"|digits_t=617128448(Exact:617128448) digits_f=6171284485(Subseq:617128448)|extra="裠\u{3000}无" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行9186(engine9186)|t=[15,25) "児镹妻瘤揪一伞⑧!轳"|f=[15,32) "児镹妻瘤揪一伞⑧!轳 玥—— ,衣"|digits_t=29769186(RepairMissing:297691386) digits_f=29769186(RepairMissing:297691386)|extra=" 玥—— ,衣" cats={"ASCII": 3, "CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行9380(engine9380)|t=[24,35) "爾咎齐流九翼氵（八）溜"|f=[21,35) "起，把爾咎齐流九翼氵（八）溜"|digits_t=2976918(None:) digits_f=782976918(None:)|extra="起，把" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行9876(engine9876)|t=[12,23) "+⒍1起易贰8丝⒋,爸"|f=[11,27) "起+⒍1起易贰8丝⒋,爸曰.=易"|digits_t=61712844(RepairMissing:617128448) digits_f=76171284401(None:)|extra="起曰.=易" cats={"ASCII": 2, "CORE/SUPP": 3} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行10107(engine10107)|t=[11,21) "就零镏私⑥⑦罢 栮坝"|f=[10,27) " 就零镏私⑥⑦罢 栮坝 曰=易陆陆"|digits_t=96467828(RepairMissing:796467828) digits_f=964678280166(None:)|extra="  曰=易陆陆" cats={"ASCII": 3, "CORE/SUPP": 4} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行10773(engine10773)|t=[14,23) "鹨1起异贰八④4⑻"|f=[14,27) "鹨1起异贰八④4⑻玥——衣"|digits_t=617128448(Exact:617128448) digits_f=617128448(Exact:617128448)|extra="玥——衣" cats={"CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行14608(engine14608)|t=[10,22) "午〽>柒久溜[衤〣三II"|f=[6,22) "②吆散〞午〽>柒久溜[衤〣三II"|digits_t=579332(None:) digits_f=21579332(None:)|extra="②吆散〞" cats={"CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行15055(engine15055)|t=[8,18) "=〤 散4〠林弃 尔"|f=[8,25) "=〤 散4〠林弃 尔'亻尔〡司⑻4"|digits_t=4472(None:) digits_f=447221484(None:)|extra="'亻尔〡司⑻4" cats={"ASCII": 2, "CORE/SUPP": 3, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行15312(engine15312)|t=[39,47) "一I~II龄⑧②"|f=[31,47) "峮 侕\"另爾児'一I~II龄⑧②"|digits_t=112082(None:) digits_f=222112082(None:)|extra="峮 侕\"另爾児'" cats={"ASCII": 3, "CORE/SUPP": 5} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行15708(engine15708)|t=[23,35) "妻（〺二）（三）溜4揪⑦"|f=[19,37) "e〔-已妻（〺二）（三）溜4揪⑦傘司"|digits_t=723497(None:) digits_f=172349734(None:)|extra="e〔-已傘司" cats={"ASCII": 2, "CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行15819(engine15819)|t=[6,18) "①起陆易⑶ er倭9er"|f=[6,22) "①起陆易⑶ er倭9er群· 聊"|digits_t=17613292(RepairMissing:176132292) digits_f=17613292(RepairMissing:176132292)|extra="群· 聊" cats={"ASCII": 1, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行16364(engine16364)|t=[20,35) "依0(VI I虾@丝企事物⑥?"|f=[12,34) "y/* ue-已依0(VI I虾@丝企事物⑥"|digits_t=051147456(None:) digits_f=1051147456(None:)|extra="y/* ue-已" cats={"ASCII": 7, "CORE/SUPP": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行18427(engine18427)|t=[16,27) "陆伊奇依貳爸（四）思扒"|f=[11,27) "物，越+仪陆伊奇依貳爸（四）思扒"|digits_t=672448(None:) digits_f=51672448(None:)|extra="物，越+仪" cats={"ASCII": 1, "CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行18720(engine18720)|t=[5,13) "奇②?san溜逝"|f=[5,22) "奇②?san溜逝\"IX /起珊 逝"|digits_t=723(None:) digits_f=723973(None:)|extra="\"IX /起珊 逝" cats={"ASCII": 6, "CORE/SUPP": 3} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行20133(engine20133)|t=[16,27) "y:i伞⑤器[揪琉叄⒉"|f=[13,27) "务贰'y:i伞⑤器[揪琉叄⒉"|digits_t=1579632(None:) digits_f=521579632(None:)|extra="务贰'" cats={"ASCII": 1, "CORE/SUPP": 2} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行20589(engine20589)|t=[4,16) "祁児鏾 ⊙⑷究 霓删师裠"|f=[3,12) " 祁児鏾 ⊙⑷究 "|digits_t=72304934(RepairMissing:723049734) digits_f=723049(None:)|extra=" " cats={"ASCII": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行21355(engine21355)|t=[5,18) "三$似零崎貳栮（四）}八罒"|f=[4,23) "衤三$似零崎貳栮（四）}八罒玥——衣\\"|digits_t=3422484(None:) digits_f=3422484(None:)|extra="衤玥——衣\\" cats={"ASCII": 1, "CORE/SUPP": 3, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行21916(engine21916)|t=[7,18) "易溜妻〤八寺鳍（四〧）"|f=[7,21) "易溜妻〤八寺鳍（四〧）『鷗鹨"|digits_t=17484747(None:) digits_f=174847476(None:)|extra="『鷗鹨" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行22198(engine22198)|t=[3,18) "锍〻一七>医児（八）si似⑻,"|f=[0,17) ">裙『锍〻一七>医児（八）si似⑻"|digits_t=217128448(RepairSame:617128448) digits_f=217128448(RepairSame:617128448)|extra=">裙『" cats={"ASCII": 1, "CORE/SUPP": 1, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行22587(engine22587)|t=[19,29) "翼陵疑器俬屋鸠49爸"|f=[16,29) "e-已翼陵疑器俬屋鸠49爸"|digits_t=11745949(None:) digits_f=111745949(None:)|extra="e-已" cats={"ASCII": 2, "CORE/SUPP": 1} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行23004(engine23004)|t=[11,22) "O〦⒐冷B遛师》轳⑺虾"|f=[13,26) "⒐冷B遛师》轳⑺虾。鸸把【"|digits_t=696467(None:) digits_f=9646728(None:)|extra="。鸸把【" cats={"CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行24424(engine24424)|t=[7,18) "⑹依齐yi[⒉扒四似吧"|f=[3,18) "玥——衣⑹依齐yi[⒉扒四似吧"|digits_t=67128448(RepairMissing:617128448) digits_f=67128448(RepairMissing:617128448)|extra="玥——衣" cats={"CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行25091(engine25091)|t=[11,20) "I栮删铃4镹妻伞俬"|f=[7,21) "VI['I栮删铃4镹妻伞俬宭"|digits_t=12304974(RepairMissing:123049734) digits_f=5112304974(None:)|extra="VI['宭" cats={"ASCII": 4, "CORE/SUPP": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行25249(engine25249)|t=[20,33) "（六） 易泣 ⑴迩捌逝师⒏"|f=[16,33) "散： 箘（六） 易泣 ⑴迩捌逝师⒏"|digits_t=112848(None:) digits_f=112848(None:)|extra="散： 箘" cats={"ASCII": 1, "CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行29250(engine29250)|t=[17,28) "衣引 霖柒8罒崎寺⑤陸"|f=[13,28) "玥—— 衣引 霖柒8罒崎寺⑤陸"|digits_t=0784456(None:) digits_f=0784456(None:)|extra="玥—— " cats={"ASCII": 1, "CORE/SUPP": 1, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行30460(engine30460)|t=[5,14) "尹奇溜亿彡②陾玖栮"|f=[5,17) "尹奇溜亿彡②陾玖栮群·聊"|digits_t=713292(None:) digits_f=713292(None:)|extra="群·聊" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行35416(engine35416)|t=[10,22) "壹s〈玲疑VII〩逝5玖"|f=[10,28) "壹s〈玲疑VII〩逝5玖\u{3000}「「寺韭捌"|digits_t=10152959(None:) digits_f=10152959498(None:)|extra="\u{3000}「「寺韭捌" cats={"CORE/SUPP": 3, "符号": 3} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行35433(engine35433)|t=[11,26) "VI 1(起1（二）爸 ⒋似覇"|f=[11,30) "VI 1(起1（二）爸 ⒋似覇越+ 仪"|digits_t=511712448(None:) digits_f=5117124481(None:)|extra="越+ 仪" cats={"ASCII": 2, "CORE/SUPP": 2} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行36328(engine36328)|t=[4,12) "鏾〼寺球⒎〘倭児"|f=[8,17) "⒎〘倭児、咝玐是》"|digits_t=3472(None:) digits_f=72484(None:)|extra="、咝玐是》" cats={"CORE/SUPP": 3, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行37011(engine37011)|t=[5,16) "V陵泣〼栮児IV〈爸事"|f=[1,16) "⒊〧I『V陵泣〼栮児IV〈爸事"|digits_t=52244(None:) digits_f=37152244(None:)|extra="⒊〧I『" cats={"ASCII": 1, "符号": 3} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行37800(engine37800)|t=[28,36) "〢揪⑴散八陆=〓"|f=[20,35) "贰《（九）企六'〢揪⑴散八陆="|digits_t=29186(None:) digits_f=29729186(None:)|extra="贰《（九）企六'" cats={"ASCII": 1, "CORE/SUPP": 4, "符号": 3} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行39333(engine39333)|t=[3,17) "⑵引⒊伍鳍究〸6⒊⒉y/*u"|f=[3,21) "⑵引⒊伍鳍究〸6⒊⒉y/*ue-》已"|digits_t=23579632(RepairMissing:213579632) digits_f=235796321(None:)|extra="e-》已" cats={"ASCII": 2, "CORE/SUPP": 1, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行39525(engine39525)|t=[16,24) "⒎刘一氵陾贰久陾"|f=[13,24) "》亦〞⒎刘一氵陾贰久陾"|digits_t=76129(None:) digits_f=176129(None:)|extra="》亦〞" cats={"CORE/SUPP": 1, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行39864(engine39864)|t=[18,29) "舞一倭盈 陕〃⒌棋九〇"|f=[18,38) "舞一倭盈 陕〃⒌棋九〇』 〚熘v叄i 倭"|digits_t=113579(None:) digits_f=1135796531(None:)|extra="』 〚熘v叄i 倭" cats={"ASCII": 4, "CORE/SUPP": 3, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行39864(engine39864)|t=[31,39) "〚熘v叄i 倭〵"|f=[18,38) "舞一倭盈 陕〃⒌棋九〇』 〚熘v叄i 倭"|digits_t=6531(None:) digits_f=1135796531(None:)|extra="舞一倭盈 陕〃⒌棋九〇』 " cats={"ASCII": 2, "CORE/SUPP": 7, "符号": 4} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行41133(engine41133)|t=[3,13) "亦零亿起私洽就斯9扒"|f=[3,16) "亦零亿起私洽就斯9扒群·聊"|digits_t=117479498(None:) digits_f=117479498(None:)|extra="群·聊" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行42145(engine42145)|t=[19,35) "er〇貳{II翼散⊙ 紦*（二）"|f=[14,37) "ue- 已er〇貳{II翼散⊙ 紦*（二）？”"|digits_t=2221082(None:) digits_f=12221082(None:)|extra="ue- 已？”" cats={"ASCII": 4, "CORE/SUPP": 1, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行44002(engine44002)|t=[23,34) "陕⑷笼妻陾!]栮泗玐飼"|f=[22,37) "「陕⑷笼妻陾!]栮泗玐飼群·聊"|digits_t=34072484(RepairMissing:340722484) digits_f=34072484(RepairMissing:340722484)|extra="「群·聊" cats={"CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行44610(engine44610)|t=[18,31) "易柒⒍ 1厁陾\\⑵（九）二"|f=[18,35) "易柒⒍ 1厁陾\\⑵（九）二玥——衣"|digits_t=1761292(None:) digits_f=1761292(None:)|extra="玥——衣" cats={"CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行44885(engine44885)|t=[14,29) "疑,玲g印?霓丝无镹si⑨巴+"|f=[21,30) "丝无镹si⑨巴+一"|digits_t=101459498(None:) digits_f=4594981(None:)|extra="一" cats={"CORE/SUPP": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行45900(engine45900)|t=[14,25) "三似!澪气児er思⑻死"|f=[10,25) "群·聊衤三似!澪气児er思⑻死"|digits_t=340722484(Exact:340722484) digits_f=340722484(Exact:340722484)|extra="群·聊衤" cats={"CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行46202(engine46202)|t=[12,23) "-鷗崎| （九）⑹衫陾"|f=[4,23) "是爾印〵\\傘  -鷗崎| （九）⑹衫陾"|digits_t=963(None:) digits_f=4213963(None:)|extra="是爾印〵\\傘  " cats={"ASCII": 3, "CORE/SUPP": 4, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行47330(engine47330)|t=[8,18) "鸠龄六泗`六奇岜鸸捌"|f=[4,18) "ue-已鸠龄六泗`六奇岜鸸捌"|digits_t=9047828(None:) digits_f=19047828(None:)|extra="ue-已" cats={"ASCII": 3, "CORE/SUPP": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行49042(engine49042)|t=[10,23) "弍&〙尹叄污祁揪〶VI氵迩"|f=[4,26) ")《【y~〧弍&〙尹叄污祁揪〶VI氵迩裙。聊"|digits_t=2379512(None:) digits_f=72379512(None:)|extra=")《【y~〧裙。聊" cats={"ASCII": 3, "CORE/SUPP": 2, "符号": 4} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行49393(engine49393)|t=[15,24) "r1e〵紦肆⑷ba"|f=[8,24) "榴疑气I>e『r1e〵紦肆⑷ba"|digits_t=18448(None:) digits_f=17118448(None:)|extra="榴疑气I>e『" cats={"ASCII": 3, "CORE/SUPP": 3, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行53954(engine53954)|t=[16,28) "貳〙易《鏾屋【起疚鹨厁亻"|f=[16,33) "貳〙易《鏾屋【起疚鹨厁亻  尔Pp"|digits_t=2135706(None:) digits_f=21357062(None:)|extra="  尔Pp" cats={"ASCII": 4, "CORE/SUPP": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行55631(engine55631)|t=[15,24) "2易〩II%I午（"|f=[15,35) "2易〩II%I午（』七《）九刘}三〝児 "|digits_t=219215(None:) digits_f=21921579632(None:)|extra="』七《）九刘}三〝児 " cats={"ASCII": 2, "CORE/SUPP": 5, "符号": 4} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行56554(engine56554)|t=[4,14) "陵遛咝liu齐坝侕玐"|f=[4,17) "陵遛咝liu齐坝侕玐群·聊"|digits_t=6467828(None:) digits_f=6467828(None:)|extra="群·聊" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行56580(engine56580)|t=[15,25) "二⒐棋遛疚一衤三捌⒍"|f=[12,25) "裙。聊二⒐棋遛疚一衤三捌⒍"|digits_t=297601386(RepairSame:297691386) digits_f=297601386(RepairSame:297691386)|extra="裙。聊" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行57761(engine57761)|t=[6,21) "医另⑴气)罒（五）（九）斯玖⒏"|f=[6,26) "医另⑴气)罒（五）（九）斯玖⒏玥——衣灵"|digits_t=11749498(RepairMissing:101749498) digits_f=117494980(None:)|extra="玥——衣灵" cats={"CORE/SUPP": 3, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行59434(engine59434)|t=[13,24) "韭磷⑥（四）锍柒8栮八"|f=[13,27) "韭磷⑥（四）锍柒8栮八裙。聊"|digits_t=90647828(RepairMissing:906467828) digits_f=90647828(RepairMissing:906467828)|extra="裙。聊" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行59534(engine59534)|t=[12,22) "侕龄貳亻尔尹彡笼⒏洱"|f=[9,22) "e-已侕龄貳亻尔尹彡笼⒏洱"|digits_t=20223082(RepairMissing:202213082) digits_f=120223082(None:)|extra="e-已" cats={"ASCII": 2, "CORE/SUPP": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行60592(engine60592)|t=[14,25) "II异 ⑶⒌企揪陸叄陾"|f=[14,31) "II异 ⑶⒌企揪陸叄陾玥 —— 衣"|digits_t=21357963(RepairMissing:213579632) digits_f=21357963(RepairMissing:213579632)|extra="玥 —— 衣" cats={"ASCII": 2, "CORE/SUPP": 2, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行61105(engine61105)|t=[11,21) "翼  〉棋轳亿散洱⑵"|f=[11,28) "翼  〉棋轳亿散洱⑵、蹴〄 尔〜一"|digits_t=176122(None:) digits_f=17612221(None:)|extra="、蹴〄 尔〜一" cats={"ASCII": 1, "CORE/SUPP": 3, "符号": 3} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行61122(engine61122)|t=[2,10) "II5球er贰仪"|f=[6,14) "er贰仪傘磷爸貳"|digits_t=25221(None:) digits_f=221302(None:)|extra="傘磷爸貳" cats={"CORE/SUPP": 4} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行62333(engine62333)|t=[11,20) "删似邻齐爾二⑷拔私"|f=[8,20) "裙。聊删似邻齐爾二⑷拔私"|digits_t=340722484(Exact:340722484) digits_f=340722484(Exact:340722484)|extra="裙。聊" cats={"CORE/SUPP": 2, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行62749(engine62749)|t=[20,37) "3④林VIIerer斯覇师y/u*"|f=[19,41) "是3④林VIIerer斯覇师y/u*e-已一"|digits_t=3451484(None:) digits_f=4345148411(None:)|extra="是e-已一" cats={"ASCII": 2, "CORE/SUPP": 3} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行63701(engine63701)|t=[21,35) "企榴易I_II〒陾倭9〚 栮"|f=[18,37) " 盈』企榴易I_II〒陾倭9〚 栮』["|digits_t=711292(None:) digits_f=1711292(None:)|extra=" 盈』』[" cats={"ASCII": 2, "CORE/SUPP": 1, "符号": 2} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行9552(engine9552)|t=[16,26) "⑦丝〦V韭⑷〤酒吧〴"|f=[14,25) "医〇⑦丝〦V韭⑷〤酒吧"|digits_t=746594498(None:) digits_f=1746594498(None:)|extra="医〇" cats={"CORE/SUPP": 1, "符号": 1} normalCJK=false gate1=false
mixed_zaogao|B2a|B2-3|行51857(engine51857)|t=[17,26) "⒐O遛泗轳奇扒陾捌"|f=[17,30) "⒐O遛泗轳奇扒陾捌就是另一"|digits_t=9646788(None:) digits_f=9646788941(None:)|extra="就是另一" cats={"CORE/SUPP": 4} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行21394(engine21394)|t=[9,21) "⑶_V齐 诌@ 陆山倭〳"|f=[4,20) "II'印 ⑶_V齐 诌@ 陆山倭"|digits_t=35763(None:) digits_f=2135763(None:)|extra="II'印 " cats={"ASCII": 4, "CORE/SUPP": 1} normalCJK=false gate1=false
mixed_zaogao|B2c|B2-3|行59362(engine59362)|t=[0,17) "57〆w侕九七>〇六〝氿易陕爸硫6"|f=[3,19) "w侕九七>〇六〝氿易陕爸硫6 无"|digits_t=5729791366(None:) digits_f=297913665(None:)|extra=" 无" cats={"ASCII": 1, "CORE/SUPP": 1} normalCJK=false gate1=false
```


## 4. S4/S5 修复后复测（终态五桶）

| 书 | 命中 | 召回 | B1 | B5a | B5b | B2a | B2b | B2c |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| anchor | 608/812 | 74.88% | 15 | 3 | 4 | 72 | 33 | 77 |
| mixed | 658/824 | 79.85% | 11 | 4 | 5 | 80 | 33 | 32 |

- B5a 从 22/24 降到 3/4：ItemCount 15+15 与 Measurement 大部分为谐音/编码数字误保护，已按族收紧。
- B5b 从 4/18 降到 4/5：mixed 的 16 条「月漪首发」类由 gate D 回收。
- 剩余缺口集中在 **B2a/B2c（final 与 target 边界不一致）**：anchor 还差 634−608=26 条。
- 典型形态：target 本身已是白名单 Exact（如 行7785 `208509369`），final 多吸 `梦，一` 等尾部散文岛，
  IoU 0.786 刚好低于 0.8；属 S4.1 的散文岛截断/词组回退缺口，需单独的边界规则与回归。
- 本轮未新增任何前缀剥离规则，未降 gate 阈值。
