# P5.9 S4 · 新书五桶（report 目标口径）

> 数据源：report 长片段（eff_len≥8）且全书**唯一定位**（`tools/recall_audit.py --out`），非 golden_wm。
> 判据：B1 无 raw 相交；B5a raw IoU≥0.8 且被 Gate1 保护（gate1_reason）；B5b raw IoU≥0.8 但 Tier::C；
> B2a final ⊃ target；B2b final ⊂ target 或多段拼合；B2c 相交但互不包含。
> 复现：`cargo test -p wm-assets --release --test buckets_p59 -- --ignored --nocapture`

## 1. 计数总表

| 书 | 分母 | 命中 | 召回 | B1 | B5a | B5b | B2a | B2b | B2c |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| anchor_zhengpai | 812 | 571 | 70.32% | 15 | 22 | 4 | 81 | 33 | 86 |
| mixed_zaogao | 824 | 609 | 73.91% | 11 | 24 | 18 | 93 | 32 | 37 |

## 2. 拦截来源 / 失败条件 / 缺失字符分布

### anchor_zhengpai

```
未召回合计 241
B5a 保护来源: {"EmoticonParen": 1, "ItemCount": 15, "Measurement": 6}
B5b 失败条件直方图: {"strong_ratio<0.4": 4}
B2b 缺失字符类别: {"ASCII": 50, "CORE汉字": 37, "EDGE_PUNCT": 7, "SUPP汉字": 3, "其它": 32, "正常汉字": 31}
可修空间估算: B2a+B2b=114（边界类），B5b=4（闸门类），B1=15（证据缺失类）
```

### mixed_zaogao

```
未召回合计 215
B5a 保护来源: {"EmoticonMirror": 1, "ItemCount": 15, "Measurement": 8}
B5b 失败条件直方图: {"homo<4": 16, "strong_ratio<0.4": 2}
B2b 缺失字符类别: {"ASCII": 41, "CORE汉字": 38, "EDGE_PUNCT": 7, "SUPP汉字": 7, "其它": 14, "正常汉字": 34}
可修空间估算: B2a+B2b=125（边界类），B5b=18（闸门类），B1=11（证据缺失类）
```

## 3. 每桶样本（≤10）

### anchor_zhengpai

**B1 样本（≤10）**

```
report行14957 engine行14957 target=[8,17) "⑥紦蹴吾把O逝冥邬" | dec=∅
report行16566 engine行16566 target=[25,36) "（八）掺球⑨霖器久务捌" | dec=[23,27) tier=Some(C) reason=None homo=2 eff=4 ratio=0.75 digit_len=1 exotic=0
report行24206 engine行24206 target=[3,12) "务伊七⑧爸O霓熘仪" | dec=∅
report行31084 engine行31084 target=[140,152) "锍捌（九）捂紦冥④龄⑤囷" | dec=∅
report行40694 engine行40694 target=[12,21) "八散零究球弃⑨武坝" | dec=∅
report行50044 engine行50044 target=[7,18) "⑥⑻玖屋坝球思陵（五）" | dec=∅
report行56232 engine行56232 target=[7,16) "引鸸冥氵鸸溜器俬⑧" | dec=[5,7) tier=Some(C) reason=None homo=0 eff=2 ratio=1.00 digit_len=0 exotic=0
report行61781 engine行61781 target=[15,25) "起貳③冥死玖弃三2私" | dec=∅
report行67666 engine行67666 target=[20,33) "引洱球衫⑵球（七）（四）拔" | dec=∅
report行68538 engine行68538 target=[3,15) "鷗-1,漆覇扒冥气⒍衣而" | dec=∅
```

**B5a 样本（≤10）**

```
report行4794 engine行4794 target=[27,42) "峮鹨⊙洱亻DX尔（三）咝玐坝似" | dec=[27,42) tier=Some(P) reason=Some(ItemCount) homo=10 eff=15 ratio=0.67 digit_len=9 exotic=1
report行5909 engine行5909 target=[9,24) "起O紦物似%liu扒VI>I漆" | dec=[9,24) tier=Some(P) reason=Some(Measurement) homo=6 eff=15 ratio=0.73 digit_len=10 exotic=2
report行9164 engine行9164 target=[10,25) "II久lin$g鷗山罢⒎⑴%散" | dec=[10,25) tier=Some(P) reason=Some(Measurement) homo=5 eff=15 ratio=0.60 digit_len=6 exotic=3
report行11445 engine行11445 target=[6,26) "（七）爾@*s&an零x⑷就〲【漆三w罒" | dec=[6,26) tier=Some(P) reason=Some(ItemCount) homo=7 eff=20 ratio=0.40 digit_len=8 exotic=2
report行16187 engine行16187 target=[10,25) "易灵依x起l泗:武韭{⒋揪|八" | dec=[10,25) tier=Some(P) reason=Some(ItemCount) homo=9 eff=15 ratio=0.67 digit_len=10 exotic=2
report行17003 engine行17003 target=[11,21) "弍IX霖污⒊⑧七盈鏾" | dec=[11,21) tier=Some(P) reason=Some(ItemCount) homo=6 eff=10 ratio=1.00 digit_len=8 exotic=3
report行18494 engine行18494 target=[7,20) "引澪一齐死污IX师（九）扒" | dec=[8,20) tier=Some(P) reason=Some(ItemCount) homo=8 eff=12 ratio=0.83 digit_len=8 exotic=1
report行23677 engine行23677 target=[20,39) "陆玐I.X⑸)扒liJMn|gsi澪午" | dec=[20,39) tier=Some(P) reason=Some(ItemCount) homo=5 eff=19 ratio=0.32 digit_len=8 exotic=3
report行29004 engine行29004 target=[19,33) "八厁磷 /IX灵祁玖邬覇\\〺" | dec=[19,32) tier=Some(P) reason=Some(ItemCount) homo=8 eff=13 ratio=0.77 digit_len=8 exotic=1
report行39291 engine行39291 target=[4,16) "起陵x⑧捂IV⑥吧起起林" | dec=[4,17) tier=Some(P) reason=Some(ItemCount) homo=6 eff=13 ratio=0.92 digit_len=8 exotic=4
```

**B5b 样本（≤10）**

```
report行3920 engine行3920 target=[12,37) "⑴l〰ing翼!七斯邬（:]〜4九）（四）（九）芭" | dec=[12,37) tier=Some(C) reason=None homo=8 eff=25 ratio=0.36 digit_len=10 exotic=1
report行5605 engine行5605 target=[6,30) "~尹lingyi起寺(<4物（九W）是久 芭?】" | dec=[6,30) tier=Some(C) reason=None homo=8 eff=24 ratio=0.33 digit_len=8 exotic=0
report行43535 engine行43535 target=[2,21) "衣e,rgling⑶侕N_邻弃司（八）" | dec=[2,21) tier=Some(C) reason=None homo=6 eff=19 ratio=0.37 digit_len=6 exotic=1
report行31652 engine行31652 target=[3,16) "鸸〇芭呜冷诌陕l/iuIX" | dec=[3,16) tier=Some(C) reason=None homo=4 eff=13 ratio=0.31 digit_len=5 exotic=1
```

**B2a 样本（≤10）**

```
report行4583 engine行4583 target=[30,39) "捂依 〩【奇罢⒏O" | dec=[30,45) tier=Some(B) reason=None homo=7 eff=15 ratio=0.53 digit_len=7 exotic=1
report行7785 engine行7785 target=[10,21) "⒉邻岜武澪就掺刘韭菱-" | dec=[10,24) tier=Some(A) reason=None homo=9 eff=14 ratio=0.93 digit_len=10 exotic=1
report行12076 engine行12076 target=[20,30) "⒉ 灵⑧⒌霖揪珊\\溜" | dec=[17,32) tier=Some(B) reason=None homo=8 eff=15 ratio=0.80 digit_len=8 exotic=3
report行19607 engine行19607 target=[5,15) "⒏〜叁 〇 ⒐冷奇〠" | dec=[5,23) tier=Some(B) reason=None homo=4 eff=18 ratio=0.50 digit_len=6 exotic=3
report行20827 engine行20827 target=[28,37) "ng〔鸠磷⒎⑨屋虾" | dec=[23,37) tier=Some(B) reason=None homo=6 eff=14 ratio=0.57 digit_len=6 exotic=2
report行24184 engine行24184 target=[37,45) "d另师氿旗③斯^" | dec=[29,45) tier=Some(B) reason=None homo=10 eff=16 ratio=0.75 digit_len=10 exotic=1
report行25266 engine行25266 target=[0,8) "（八）⑶霖镹〇旗" | dec=[0,15) tier=Some(B) reason=None homo=8 eff=15 ratio=0.67 digit_len=7 exotic=1
report行25970 engine行25970 target=[6,19) "覇掺邻久⊙齐咎VVI&II" | dec=[1,19) tier=Some(B) reason=None homo=8 eff=18 ratio=0.78 digit_len=11 exotic=3
report行27158 engine行27158 target=[4,12) "器⑵③邻是氿.齐" | dec=[4,15) tier=Some(A) reason=None homo=7 eff=11 ratio=0.82 digit_len=9 exotic=2
report行27634 engine行27634 target=[12,20) "二淋《⑧五龄⑼衤" | dec=[12,27) tier=Some(B) reason=None homo=9 eff=15 ratio=0.73 digit_len=9 exotic=2
```

**B2b 样本（≤10）**

```
report行2357 engine行2357 target=[13,28) "〢〗②冥〓〛⒏五/另酒〻⒊熘镹" | dec=[18,28) tier=Some(B) reason=None homo=5 eff=10 ratio=0.70 digit_len=6 exotic=3
report行4720 engine行4720 target=[4,25) ";八衤〒三玲揪F_另霓〣j iu《〦n污扒" | dec=[16,25) tier=Some(C) reason=None homo=2 eff=9 ratio=0.22 digit_len=2 exotic=0
report行6011 engine行6011 target=[14,31) "⑵1玖冥武IIIb(a起依-氵}S" | dec=[18,31) tier=Some(B) reason=None homo=4 eff=13 ratio=0.46 digit_len=3 exotic=1
report行7900 engine行7900 target=[4,23) "....踆弃y爾衤三零是⒐D⒎  厁思" | dec=[9,23) tier=Some(B) reason=None homo=8 eff=13 ratio=0.77 digit_len=7 exotic=2
report行10055 engine行10055 target=[4,22) "...①倭球^鏾*〺贰龄〖〺祁私]扒" | dec=[10,22) tier=Some(B) reason=None homo=6 eff=12 ratio=0.50 digit_len=6 exotic=0
report行11678 engine行11678 target=[3,16) "弃淋八污（四）VI覇霓#奇" | dec=[3,13) tier=Some(B) reason=None homo=6 eff=10 ratio=0.80 digit_len=7 exotic=1
report行13935 engine行13935 target=[3,15) "漆^贰⒊ 球⑷ ⑼七删寺" | dec=[9,15) tier=Some(B) reason=None homo=3 eff=6 ratio=0.83 digit_len=5 exotic=2
report行16864 engine行16864 target=[26,40) "一I球⑴鳍寺污咎肆揪VIII" | dec=[29,40) tier=Some(B) reason=None homo=6 eff=11 ratio=1.00 digit_len=8 exotic=2
report行26050 engine行26050 target=[19,33) "亻?尔⒐球呜伞吧qi亦（三）" | dec=[24,33) tier=Some(B) reason=None homo=5 eff=9 ratio=0.78 digit_len=5 exotic=0
report行27290 engine行27290 target=[5,19) "VI紦韭呜爸冷（四）球（五）" | dec=[5,15) tier=Some(B) reason=None homo=5 eff=10 ratio=0.70 digit_len=6 exotic=1
```

**B2c 样本（≤10）**

```
report行586 engine行586 target=[3,13) "奇陾X③O咝（九）旗" | dec=[3,16) tier=Some(P) reason=Some(ItemCount) homo=7 eff=13 ratio=0.62 digit_len=8 exotic=2
report行1324 engine行1324 target=[20,29) "旗栮 III 冥肆" | dec=[17,27) tier=Some(C) reason=None homo=3 eff=10 ratio=0.80 digit_len=4 exotic=1
report行1967 engine行1967 target=[7,21) "舞亦（七%）玐（八）冥⒎榴I" | dec=[7,17) tier=Some(P) reason=Some(Measurement) homo=5 eff=10 ratio=0.50 digit_len=4 exotic=0
report行2759 engine行2759 target=[6,17) "扒san冥镹零弃鸠洽芭" | dec=[6,10) tier=Some(P) reason=Some(PureAscii) homo=1 eff=4 ratio=1.00 digit_len=2 exotic=0
report行3196 engine行3196 target=[4,16) "另玐掺笼IX冥企韭呜吧一" | dec=[4,10) tier=Some(C) reason=None homo=4 eff=6 ratio=1.00 digit_len=4 exotic=1
report行4260 engine行4260 target=[7,19) "...弃冥捌焐是留⑧奇祁" | dec=[12,19) tier=Some(C) reason=None homo=6 eff=7 ratio=1.00 digit_len=7 exotic=1
report行5280 engine行5280 target=[2,11) "拔彡铃揪冥⒎_韭邬" | dec=[7,17) tier=Some(B) reason=None homo=4 eff=10 ratio=0.50 digit_len=5 exotic=1
report行6203 engine行6203 target=[3,14) "..妻洱III另（四）" | dec=[5,22) tier=Some(B) reason=None homo=6 eff=17 ratio=0.82 digit_len=7 exotic=1
report行8179 engine行8179 target=[13,25) "坝san淋韭V〇霓咎呜紦" | dec=[13,20) tier=Some(C) reason=None homo=3 eff=7 ratio=0.86 digit_len=5 exotic=0
report行8402 engine行8402 target=[7,22) "弍 球⑻⑸+淋⒐（[三）⑥久." | dec=[10,24) tier=Some(B) reason=None homo=4 eff=14 ratio=0.64 digit_len=7 exotic=4
```

### mixed_zaogao

**B1 样本（≤10）**

```
report行617 engine行617 target=[4,13) "贰冥贰鸸吆⑶令覇⑵" | dec=∅
report行15717 engine行15717 target=[9,18) "蹴淋⑹4鹨霓罢児8" | dec=∅
report行21724 engine行21724 target=[13,23) "一亿冥起捌罒⒎罒儛留" | dec=∅
report行28374 engine行28374 target=[31,40) "艺霓遛仪鏾弍児玖迩" | dec=∅
report行35445 engine行35445 target=[10,23) "（一）铃棋覇斯霓⒋⑤】r遛" | dec=∅
report行46416 engine行46416 target=[34,43) "貳霖⑵貳吆鏾冥⑧陾" | dec=∅
report行46720 engine行46720 target=[4,16) "棋倭氵球^-死疚7$珊4" | dec=∅
report行55959 engine行55959 target=[9,20) "霓②衤三球肆氿泣珊肆〄" | dec=∅
report行57459 engine行57459 target=[6,17) "洱〇鸸二印厁球@?扒尔" | dec=∅
report行63057 engine行63057 target=[8,18) "弍霖弍爾一〱伞球扒栮" | dec=∅
```

**B5a 样本（≤10）**

```
report行59291 engine行59291 target=[6,27) "越漪陕si澪;VII児亻尔%寺坝（@T四）" | dec=[6,27) tier=Some(P) reason=Some(Measurement) homo=9 eff=21 ratio=0.71 digit_len=10 exotic=1
report行8540 engine行8540 target=[0,18) "/衣陵亿qi师呜镹 是IX坝 y/*" | dec=[0,22) tier=Some(P) reason=Some(ItemCount) homo=9 eff=22 ratio=0.59 digit_len=9 exotic=1
report行8575 engine行8575 target=[12,27) "易 冷气覇 >泗棋IV%邬VI" | dec=[12,27) tier=Some(P) reason=Some(Measurement) homo=6 eff=15 ratio=0.67 digit_len=9 exotic=2
report行9943 engine行9943 target=[5,18) "镏Ix7w依II,8泗寺坝" | dec=[5,18) tier=Some(P) reason=Some(ItemCount) homo=5 eff=13 ratio=0.69 digit_len=8 exotic=2
report行11175 engine行11175 target=[10,28) "〢%艺（七〶）溜1〜删〖⒉贰⑼e_r" | dec=[11,28) tier=Some(P) reason=Some(Measurement) homo=5 eff=17 ratio=0.41 digit_len=7 exotic=2
report行13387 engine行13387 target=[9,23) "吆另祁扒⑷qi⑷⑤轳Q*U-" | dec=[9,22) tier=Some(P) reason=Some(EmoticonMirror) homo=5 eff=13 ratio=0.77 digit_len=8 exotic=3
report行18808 engine行18808 target=[6,20) "%意〇吆祁F似⑤F揪师久ba" | dec=[4,20) tier=Some(P) reason=Some(Measurement) homo=7 eff=16 ratio=0.62 digit_len=11 exotic=1
report行21205 engine行21205 target=[18,34) "<艺 林;壹奇咝武IX私I,X拔" | dec=[18,34) tier=Some(P) reason=Some(ItemCount) homo=7 eff=16 ratio=0.56 digit_len=10 exotic=3
report行22241 engine行22241 target=[17,29) "亿冷异旗逝午九IVIX拔" | dec=[17,29) tier=Some(P) reason=Some(ItemCount) homo=7 eff=12 ratio=0.92 digit_len=8 exotic=2
report行22558 engine行22558 target=[7,25) "a児就（七）liu鸠];yi珊坝⑥%" | dec=[7,25) tier=Some(P) reason=Some(Measurement) homo=6 eff=18 ratio=0.67 digit_len=9 exotic=1
```

**B5b 样本（≤10）**

```
report行1956 engine行1956 target=[31,39) "月~漪*首=发|" | dec=[31,39) tier=Some(C) reason=None homo=0 eff=8 ratio=0.75 digit_len=0 exotic=0
report行7483 engine行7483 target=[4,12) "月~漪*首!发#" | dec=[4,12) tier=Some(C) reason=None homo=0 eff=8 ratio=0.75 digit_len=0 exotic=0
report行12251 engine行12251 target=[2,10) "月$漪^首&发!" | dec=[2,11) tier=Some(C) reason=None homo=0 eff=9 ratio=0.67 digit_len=0 exotic=0
report行18021 engine行18021 target=[8,17) "-月_漪*首^发@" | dec=[8,17) tier=Some(C) reason=None homo=0 eff=9 ratio=0.67 digit_len=0 exotic=0
report行19092 engine行19092 target=[4,13) ".月#漪%首&发*" | dec=[4,13) tier=Some(C) reason=None homo=0 eff=9 ratio=0.67 digit_len=0 exotic=0
report行21942 engine行21942 target=[1,9) "月-漪~首*发#" | dec=[1,9) tier=Some(C) reason=None homo=0 eff=8 ratio=0.75 digit_len=0 exotic=0
report行22807 engine行22807 target=[5,13) "月|漪=首&发#" | dec=[5,13) tier=Some(C) reason=None homo=0 eff=8 ratio=0.75 digit_len=0 exotic=0
report行23384 engine行23384 target=[2,10) "月^漪&首$发@" | dec=[2,10) tier=Some(C) reason=None homo=0 eff=8 ratio=0.75 digit_len=0 exotic=0
report行26256 engine行26256 target=[4,12) "月%漪$首#发!" | dec=[4,11) tier=Some(C) reason=None homo=0 eff=7 ratio=0.86 digit_len=0 exotic=0
report行28381 engine行28381 target=[10,18) "月_漪~首#发*" | dec=[10,18) tier=Some(C) reason=None homo=0 eff=8 ratio=0.75 digit_len=0 exotic=0
```

**B2a 样本（≤10）**

```
report行7183 engine行7183 target=[5,14) "栎怡yi龄气捌死妻" | dec=[5,20) tier=Some(B) reason=None homo=9 eff=15 ratio=0.80 digit_len=9 exotic=0
report行43204 engine行43204 target=[3,12) "越漪弍意⑶午弃鸠琉" | dec=[3,15) tier=Some(A) reason=None homo=9 eff=12 ratio=1.00 digit_len=10 exotic=2
report行2628 engine行2628 target=[7,21) "伞⑷龄齐（ 二 ）迩 斯巴事" | dec=[3,21) tier=Some(B) reason=None homo=9 eff=18 ratio=0.72 digit_len=10 exotic=1
report行4241 engine行4241 target=[31,41) "一^另漆巴罒⑺死洽翏" | dec=[31,44) tier=Some(B) reason=None homo=10 eff=13 ratio=0.92 digit_len=8 exotic=1
report行5507 engine行5507 target=[13,27) "弃児II I邻死〱韭VII3" | dec=[13,33) tier=Some(B) reason=None homo=8 eff=20 ratio=0.75 digit_len=12 exotic=3
report行5964 engine行5964 target=[7,21) "棋 （六） 依叄\\⑵二鸠亻尔" | dec=[2,21) tier=Some(B) reason=None homo=10 eff=19 ratio=0.58 digit_len=8 exotic=1
report行6111 engine行6111 target=[5,13) "艺铃qi⒏〵寺祁" | dec=[5,25) tier=Some(A) reason=None homo=7 eff=20 ratio=0.70 digit_len=9 exotic=2
report行6111 engine行6111 target=[14,25) "》L死⑸liu麇〱l舞" | dec=[5,25) tier=Some(A) reason=None homo=7 eff=20 ratio=0.70 digit_len=9 exotic=2
report行6337 engine行6337 target=[1,11) "（<一）霖亦棋si捂" | dec=[1,17) tier=Some(B) reason=None homo=6 eff=16 ratio=0.62 digit_len=8 exotic=1
report行6398 engine行6398 target=[2,13) "瘤1qi意児 玐私咝紦" | dec=[1,15) tier=Some(A) reason=None homo=9 eff=14 ratio=0.79 digit_len=10 exotic=0
```

**B2b 样本（≤10）**

```
report行9781 engine行9781 target=[36,55) "-月* 漪/倭 另児亻尔盈&氵冥捌 陾" | dec=[36,51) tier=Some(B) reason=None homo=7 eff=15 ratio=0.73 digit_len=3 exotic=0
report行36752 engine行36752 target=[23,41) "-月*漪/翼球棋（八）（四）7似⑤⑹" | dec=[30,41) tier=Some(B) reason=None homo=4 eff=11 ratio=0.55 digit_len=7 exotic=2
report行42736 engine行42736 target=[10,25) "$2久霓⒍韭I%衫扒翏悦/ 怡" | dec=[14,25) tier=Some(B) reason=None homo=5 eff=11 ratio=0.82 digit_len=6 exotic=2
report行63526 engine行63526 target=[2,16) "柳 衣霓依 鸸扒私逝捌阅-漪" | dec=[6,16) tier=Some(B) reason=None homo=6 eff=10 ratio=0.90 digit_len=4 exotic=0
report行2314 engine行2314 target=[4,17) "qun医冥盈弃俬洽玖师⑼坝" | dec=[9,17) tier=Some(B) reason=None homo=7 eff=8 ratio=1.00 digit_len=8 exotic=1
report行8182 engine行8182 target=[1,15) "引〕〇伊起私伍9〔罒疚〷〶紦" | dec=[4,15) tier=Some(B) reason=None homo=7 eff=11 ratio=0.64 digit_len=7 exotic=0
report行8403 engine行8403 target=[23,42) "铃》〗一霓 )似捂` 揪逝蹴坝{〢3d" | dec=[28,39) tier=Some(B) reason=None homo=6 eff=11 ratio=0.55 digit_len=3 exotic=0
report行11406 engine行11406 target=[19,32) "妻)児氵冥咝韭 祁（三）私" | dec=[24,32) tier=Some(B) reason=None homo=5 eff=8 ratio=0.62 digit_len=5 exotic=0
report行11597 engine行11597 target=[14,31) ".亿jiu球6IV刘齐ba洱;!拔" | dec=[20,31) tier=Some(B) reason=None homo=4 eff=11 ratio=0.73 digit_len=7 exotic=1
report行14862 engine行14862 target=[7,19) "伊玲⑴霓?事务韭R肆玖捌" | dec=[11,19) tier=Some(B) reason=None homo=6 eff=8 ratio=0.75 digit_len=6 exotic=0
```

**B2c 样本（≤10）**

```
report行6188 engine行6188 target=[5,19) "骑士就是一个月=漪|首&发%" | dec=[11,20) tier=Some(C) reason=None homo=1 eff=9 ratio=0.78 digit_len=1 exotic=0
report行19974 engine行19974 target=[6,19) "児意删焐霓蹴⒍叁栮月/漪-" | dec=[11,19) tier=Some(C) reason=None homo=3 eff=8 ratio=0.88 digit_len=2 exotic=1
report行25365 engine行25365 target=[1,10) "/月・漪／首＊发ー" | dec=[6,9) tier=Some(P) reason=Some(NoCjkHomophone) homo=0 eff=3 ratio=1.00 digit_len=0 exotic=0
report行57883 engine行57883 target=[3,14) "越已⑼球锍死陆起覇尔疤" | dec=[3,6) tier=Some(C) reason=None homo=2 eff=3 ratio=1.00 digit_len=2 exotic=1
report行977 engine行977 target=[15,24) "似气（〜四）呜镏〦" | dec=[9,23) tier=Some(B) reason=None homo=8 eff=14 ratio=0.57 digit_len=8 exotic=0
report行1206 engine行1206 target=[10,23) "骑7⑵删铃似4韭VII掺师" | dec=[11,26) tier=Some(B) reason=None homo=7 eff=15 ratio=0.87 digit_len=12 exotic=2
report行1215 engine行1215 target=[8,19) "引O⑴器是洽 咎siI" | dec=[9,22) tier=Some(P) reason=Some(ItemCount) homo=5 eff=13 ratio=0.62 digit_len=9 exotic=3
report行1480 engine行1480 target=[5,20) "依ling霓拔斯霓IV屋liu" | dec=[14,20) tier=Some(P) reason=Some(PureAscii) homo=1 eff=6 ratio=1.00 digit_len=3 exotic=1
report行1633 engine行1633 target=[12,21) "锍泗锍霓8倭〥巴〄" | dec=[5,15) tier=Some(C) reason=None homo=3 eff=10 ratio=0.30 digit_len=2 exotic=1
report行2527 engine行2527 target=[39,52) "-（六）壹泣疑貳紦是四紦;" | dec=[36,51) tier=Some(B) reason=None homo=11 eff=15 ratio=0.80 digit_len=8 exotic=0
```

## 4. 可修空间与 78% 目标可行性

| 书 | 当前命中 | 78% 需命中 | 缺口 | B2a | B2a+B2b+B2c 全修上限 |
|---|---:|---:|---:|---:|---:|
| anchor_zhengpai | 571/812 | 634 | 63 | 81 | 771/812 = 94.95% |
| mixed_zaogao | 609/824 | 643 | 34 | 93 | 771/824 = 93.57% |

**结论**：
- 缺口（anchor 63 / mixed 34，按 78% 向上取整）均小于单桶 B2a（81 / 93），78% 在**边界精修**可修空间内，不需要动 gate 阈值。
- B5a（ItemCount 15/15，Measurement 6/8）是 Gate1 保护命中，按铁律不得削弱，不计入可修。
- B5b 中 mixed 16 条为 `月漪首发` 类无数字品牌锚（homo<4），属 C 分支结构性缺口，需单独裁决，本轮不改。
- B1（15 / 11）为 raw 完全无相交，属证据缺失，修复成本最高。
- B2b 缺失字符以 ASCII（50/41）与 CORE/正常汉字（68/72）为主，说明尾吸收/左扩展不足，而非资产缺字。
