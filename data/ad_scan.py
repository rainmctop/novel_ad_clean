# -*- coding: utf-8 -*-
"""
小说txt广告混淆扫描器 v6.2.0 -> 生成 ad_report.md 和 ad_report.json
与小说txt同目录运行: python ad_scan.py
AdCleaner.py

 v6.2.0 (配置统一 + 计分唯一化):
 1. 全部可调参数(计分权重/阈值/开关/字符表)集中到顶层CONFIG字典统一管理,
    一次解包为全局名字, 改配置只动CONFIG一处;
 2. 计分实现唯一化: 新增score_line_detail() — 同时返回
    (score, region_idx, regions, detail明细), main流程(line_score)与
    api_detect()共用同一实现, 删除API中抄写第二遍的计分逻辑, 口径永远一致;
 3. 硬编码入配置: 正则/骨架单次计分上限(SCORE_REGEX_MAX)、候选最大跨度
    (CAND_MAX_SPAN)、被拒片段上限(REJECTS_MAX)、收缩后最少保留
    (SPAN_MIN_KEEP_WITH_REGEX/SPAN_MIN_KEEP_DEFAULT)、空白命中开关
    (WHITESPACE_MATCH_ENABLE, 原kk)、骨架最大变体数(SKELETON_MAX_VARIANTS);

Adscan.py v6.1.9g (P4角组合切割): _edge_word_shrink() 新增 P4:
 词组在2~6字任意位置被插广告的统一解。
 组合 = line[ns-i1:ns](左外侧) + line[ns:ns+j1](左内侧)
      + line[ne-j2:ne](右内侧) + line[ne:ne+i2](右外侧),
 i1+j1+j2+i2=词长L∈[2,PHRASE_MAX_LEN], j1+j2≥1,
 整串与PHRASES精确命中 → 切出内侧部分。
 覆盖: P1L/P1R/P2L/P2R/P2LR/P3L/P3R 全部旧几何
     + 新增 半截吞入(B2)/含正常字劈开(B1')/左片吞入(B3')/两侧各吞(B4)。
 守卫: 切出字须为汉字∪中文标点(词组表含"“是。”"类),
       切出位不在region(正则证据优先); 切空由6.1.9b复核兜底。
 旧规则全部保留(P4对region内的锚字不启动, 由P1/P2/P3接管), 零回归。

Adscan.py v6.1.9f (P3完整词组跨边缘切割):
 供"锚字居中、两侧均有上下文"的条目(如"“是。”"):
 广告侧上下文在span内, 正文侧上下文在span外,
 窗口跨右/左边缘且整串∈PHRASES → 只切锚字1字。

Adscan.py v6.1.9e (P2泛化多字词组): P2R/P2L/P2LR 枚举切分点:
 外侧i字+内侧j字(i+j=词长≤6)精确匹配, 优先长词组;
 P2LR增加全体切出位region守卫。

Adscan.py v6.1.9c (被拒片段记录):
 1. find_ad_spans() 新增可选参数 rejects=None: 传入列表时, 记录每个
    被复核拒绝的候选片段 {span/text/after/reason}
    (强字复核不够/长度复核不够两类拒因)
 2. api_detect() 输出 rejects 字段, 供GUI解释"为什么怀疑行却无片段"

Adscan.py v6.1.9b (收缩后强字符复核): 后处理1中,
 非特殊span(无正则命中且外文<3)收缩后强字数<NORMAL_AD_MIN_WS
 则整体丢弃 — 防「意思......」类误留(候选期靠边缘强字擦线,
 切掉后只剩弱内容)

Adscan.py v6.1.9a (bug修复): 删除span合并段残留的删除式死代码
 (insert(i,pop(i)) + del导致IndexError: pop index out of range)

Adscan.py v6.1.9 (结构化阶段演变):
 1. find_ad_spans(traces=[]) 时, traces 收集每个span的【增量步骤】列表
    (每步形如 "左切除: -姬" / "左扩展: +（" / "尾吸收R: +asᎥ8"),
    不再输出"初始:全文"/"收缩[全文]→[全文]"类整段文本
 2. 日志串(detect_reason)与traces同源: 由步骤列表拼接, 报告/JSON同步精简
 3. api_detect() 输出的 spans[i].steps = 步骤列表 (trace字段保留为拼接串)

Adscan.py v6.1.8 (外部API): api_init/api_detect; 空白命中可视化
Adscan.py v6.1.7 (P2跨广告词组切割): P2R/P2L/P2LR
Adscan.py v6.1.6: 移除jieba依赖
Adscan.py v6.1.5: 旧入DIGIT_HOMO['9']; 起入C4b; 手写表补词
Adscan.py v6.1.4: 尾吸收
Adscan.py v6.1.3: 死区不复活; C4b语法字
Adscan.py v6.1.2: P1L/P1R解除region守卫
Adscan.py v6.1.1: 凝聚度过滤
Adscan.py v6.0.9: no_regrow
Adscan.py v6.0.8: PHRASES固定词组/P1L/P1R/迭代收缩
"""

SCANNER_VERSION = "6.2.0"

import time, functools
from collections import defaultdict

_TIMERS = defaultdict(float)
_COUNTS = defaultdict(int)
_T_START = time.perf_counter()

import os, re, glob, datetime, unicodedata, json

try:
    BASE = os.path.dirname(os.path.abspath(__file__))
except NameError:
    BASE = os.getcwd()

try:
    import homophone
    _HAS_PHONE = True
except ImportError:
    _HAS_PHONE = False


# ================== 耗时测量 ==================
def timed(fn):
    name = f"{fn.__name__}()"

    @functools.wraps(fn)
    def wrapper(*a, **kw):
        t0 = time.perf_counter()
        try:
            return fn(*a, **kw)
        finally:
            _TIMERS[name] += time.perf_counter() - t0
            _COUNTS[name] += 1
    return wrapper


def timer_report(title="耗时分布"):
    wall = time.perf_counter() - _T_START
    rest = wall - sum(_TIMERS.values())
    print(f"\n===== {title} (墙钟 {wall:.2f}s) =====")
    print(f"{'阶段':<21}{'次数':>10}{'累计s':>9}{'占比':>9}{'均次ms':>9}")
    print("-" * 65)
    for name, t in sorted(_TIMERS.items(), key=lambda x: -x[1]):
        print(f"{name:<28}{_COUNTS[name]:>10,}{t:>9.3f}{t/wall:>8.1%}"
              f"{t/_COUNTS[name]*1000:>9.4f}")
    print(f"{'(未计入的其余部分)':<20}{'':>10}{rest:>9.3f}{rest/wall:>8.1%}")


# ==================================================================
# ==================== 统一配置区 (v6.2.0) ==========================
# 所有可调参数集中在本字典: 计分权重 / 阈值 / 开关 / 字符表。
# 改配置只动 CONFIG, 解包后代码各处按名字引用, 全局生效。
# ==================================================================
CONFIG = {
    # ---------------- 计分权重 (line_score / api 共用) ----------------
    "SCORE_REGEX_MAX": 3,        # 单次正则命中最多计分 (骨架折叠同此上限)
    "SCORE_CORE": 1.0,           # CORE广告字每字计分
    "SCORE_SUPP": 0.99,           # SUPP辅助字每字计分
    "SCORE_STRONG": 1.0,         # 其他强字符每字计分
    "PLAIN_WEIGHT": 0.5,         # 普通数字每字计分
    "PLAIN_CAP": 3,              # 普通数字计分种类上限
    "SCORE_EDGE_PUNCT": 0.1,     # 边缘标点每个计分
    "SCORE_EDGE_PUNCT_CAP": 5,   # 边缘标点计分个数上限

    # ---------------- 怀疑行 / 片段判定 ----------------
    "SUSPECT_THRESHOLD": 7,      # 怀疑行计分阈值
    "NORMAL_AD_MIN_LEN": 8,      # 普通片段最短有效长度
    "NORMAL_AD_MAX_LEN": 26,     # 普通片段最长有效长度
    "NORMAL_AD_MIN_WS": 3,       # 普通片段最少强字符数
    "NORMAL_AD_RATIO_THRESH": 0.3,   # 普通片段强字符占比阈值
    "SPECIAL_AD_MIN_LEN": 4,     # 特殊片段(有正则/外文证据)最短长度
    "SPECIAL_AD_MAX_LEN": 29,    # 特殊片段最长长度
    "SPECIAL_AD_MIN_WS": 1,      # 特殊片段最少强字符数
    "SPECIAL_AD_RATIO_THRESH": 0.2,  # 特殊片段强字符占比阈值
    "CAND_MAX_SPAN": 40,         # 候选片段枚举最大跨度
    "SPAN_MIN_KEEP_WITH_REGEX": 2,   # 收缩后最少保留(有正则证据)
    "SPAN_MIN_KEEP_DEFAULT": 5,      # 收缩后最少保留(无正则证据)
    "REJECTS_MAX": 20,           # 被拒片段记录上限
    "WHITESPACE_MATCH_ENABLE": 1,    # 是否启用单/双空格广告正则(原kk)

    # ---------------- v5.9.23 边缘组词开关 ----------------
    "EDGE_BIGRAM_ENABLE": 1,         # 总开关: 0=完全关闭组词判定
    "EDGE_BIGRAM_SHRINK": 1,         # 收缩端开关
    "EDGE_BIGRAM_EXPAND_BLOCK": 1,   # 扩展端开关(链条连续保护)
    "EDGE_BIGRAM_AUTO_STAT": 1,      # 自统计: 从低分行自动学习组词表
    "EDGE_BIGRAM_USE_MANUAL": 1,     # 是否启用手写组词表
    "EDGE_BIGRAM_MIN_FREQ": 3,       # 自统计频次阈值

    # ---------------- v6.0.8+ 固定词组机制 ----------------
    "EDGE_WORD_CUT_ENABLE": 1,       # 总开关: 词组切割/叠字/叠词/句首虚词+no_regrow
    "EDGE_WORD_PUNCT_SHRINK": 1,     # 收缩时剥离边缘的中文标点与空白
    "PHRASE_MAX_LEN": 6,             # 词组最大长度
    "PHRASE_COHESION_RATIO": 20,     # 凝聚度阈值: R=freq*总对数/(cnt(a)*cnt(b))
    "EDGE_ABSORB_ENABLE": 1,         # 尾吸收(广告尾部字母数字串)
    "EDGE_ABSORB_CAP": 8,            # 每侧最多吸收字符数
    # 句首虚词切割白字表(C4: 外侧中文标点+边缘字+内侧正常汉字)
    "SENTENCE_INITIAL_CUT": frozenset("是"),
    # 右边缘语法字(C4b: 边缘字+外侧正常字∈自统计表即切)
    "GRAMMAR_RIGHT_CUT": frozenset("是一起"),
    # 手工词组兜底: 低频词组登记。例: {"洛丝薇瑟", "薇瑟"}
    "MANUAL_PHRASES": set(),

    # ---------------- 骨架折叠 ----------------
    "SKELETON_MAX_VARIANTS": 64,     # 骨架扫描最大变体组合数

    # ---------------- 字符表配置 ----------------
    "PLAIN_NUMERALS": set("0123456789０１２３４５６７８９零一二三四五六七八九十百千万俩两"),
    "NUM_RANGES": [
        (0x2460, 0x24FF), (0x2776, 0x2793), (0x2070, 0x2079),
        (0x2160, 0x217F), (0xFF10, 0xFF19), (0x00B2, 0x00B3),
        (0x00B9, 0x00B9), (0x1D400, 0x1D7FF),
    ],
    "EDGE_PUNCT": set(
        "*.,;~$()/_!?:#@&+=<>[]{}\\|"
        "-%\u00b7\u30fb\uffe5\u00a5\uff01\uff1f'\""
        "\uff08\uff09"
        "《》"
    ),
    "CJK_TEXT_PUNCT": set("，。！？、；：\u201c\u201d\u2018\u2019…—·～"),
    "ZERO_WIDTH": set("\u200b\u200c\u200d\u2060\ufeff"),
    "NO_EXPAND_PUNCT": set("!！,，.。?？;；'\"‘’“”"),
    "AD_PINYINS": ['yi', 'yin', 'er', 'san', 'shan', 'si', 'shi', 'wu',
                   'liu', 'qi', 'ba', 'jiu', 'ling', 'lin', 'yue', 'qun',
                   'liao'],
    "CUTOFF_EXTRA": set('了亡小听黛它难说母言支枝汁肢怠块艾听卷箩冽洌珞也吃'),
    "CUTOFF_CHARS": r"[或者准备即便没希西茜下次社镇东见了妈长出来带待代薇安呆戴腿忒烈冽洌贷肢怠玉鱼字电店质汁又植可只指知直之支枝想到本个多少间加家价格类容客会开脸点着岁秒分天年故用在这情那部道到步簿卷章片篇黑紫面你过我她他它祂的得地大小姐妹兄弟父母克脑袋头足脚手前后左右好微坏怪让夫副幅刀拉垃科杯样倍贝辈句巨锯话力理利花画哗啦划拉菲特和娜喝盒河呵看芙卡雅亚丫呀莉丽娅说公主王子艾爱埃些独件蕾罗洛木萝珞箩尼妮妳米祢弥蜜咪快慢块葡萄红您颤抖突然身第等体泡考玛麻德将不同桶统串逃菈刻客夏俏皮笑哭纳方内外区眼神]",
    "DIGIT_HOMO": {
        '1': "艺盈仪异意一翼壹怡亦①⑴疑医印吆易亿已",
        '2': "貳爾栮弍二②⑵洱尔侕児迩鸸贰〻",
        '3': "傘山Ȝ衫三彡掺叄鏾③⑶删陕珊",
        '4': "是俬丝死似司咝四寺泗罒飼事④⑷斯私思师肆",
        '5': "呜ᵥ伍午务V巫⑤⑸无勿邬误吴物武焐屋",
        '6': "轳镏陆留熘陸鹨遛硫⑥⑹瘤琉流刘",
        '7': "旗祺骐弃棋⑺洽柒祁琦妻鳍漆⑦奇起企器祁戚气齐七",
        '8': "⑻玐捌扒疤拔八芭覇⑧巴吧坝岜紦罢靶把",
        # v6.1.5: +旧
        '9': "揪镹玖\u247c氿酒\u2491\u247c久究咎韭鸠就救九旧",
        '0': "令铃邻玲淩棂柃霖淋磷龄笼⓪澪⊙琳曰灵疚泠苓鸥嚄○鸥临",
    },
    "EXTRA_WORDS": {'群': "群裙宭麇囷箘峮帬君", '聊': "聊翏", '人': "陾亻"},
    "SPECIAL_SYMBOLS": "∞%^∠踆〼霓Ⴙɘ冷іṽ踆𝟁球ս诌ᑎꬲᖇ霓𝘒Ƨ⁤‏𝗡𐍇‎ԛɲ冷𐍅𝛆栎Ꮕη𝙰ↀ〫〬〶ι倭ι倭⁣羣绫灵猛萌梦〓〃逡冥引乆丩〜〾〟〭〇〽〆〠〄〰〈〉羊〯〞悦〮〚〛〖〗〘〙〔〕Ⅹ∆~『』⊖〤〧〨ƻ‍𝖟〩々↗°虾ῨᏬ",
    "SUPPLEMENT_STR": (
        "另陵灵零"
        "伊衣依裠"
        "散叁伞韮"
        "饲"
        "五捂舞污"
        "六柳溜榴"
        "爸笆"
        "衤叭帬韭越玥衿袂褵襕襦褴襫襳襴襵襶襷襸襹襺襻襼襽襾覀"
        "罒罓囗冂凵匚匸冖冫凩刂匕乚亻亠囗宀尸户忄扌攵气氵氺灬犭纟"
        "尹逝儛崎锍泣鷗蹴厁吾舅"
    ),
    "_FOLD_GROUPS": {
        'y': 'Ⴟψу\u2d08ῨүႬჼ',
        'b': 'ƅ𐌁',
        'a': 'аꭺα',
        'v': 'ν',
        'j': 'ɉ',
        'i': 'Ꭵɩӏі⍳',
        'l': 'ӏ𐌋І',
        'u': 'սụꭒ𐌵ųυ',
        'r': 'ᴦꭱᚱгɾ',
        'n': 'ꞥпո𐌍',
        'e': 'ꬲ𝛆Ꮕɘеℯҽℓε᧙',
        'q': 'ԛǫꝗᑫϙ',
        's': 'Ƨѕ',
        'x': '𐍇',
        'w': '𐍅',
    },
    # v6.1.9d: 裙 入CORE后的防误切搭配 等
    "EDGE_BIGRAM_MANUAL": frozenset({
        # 数字/读音字做正常语素
        "第二", "十一", "十二", "十三", "十四", "十五", "十六", "十七",
        "十八", "十九", "二十", "三十", "四十", "五十", "六十", "七十",
        "八十", "九十", "二人", "二月", "二日", "二手", "二者", "三山",
        "三人", "三日", "三月", "四处", "四周", "四季", "五月", "五日",
        "六月", "七月", "七日", "八月", "八日", "九月", "九日", "十月",
        "十日", "十分", "千金", "万事", "万众", "万年", "第七", "第九",
        "七天", "九天",
        "究竟", "之一", "都是",
        # CORE 常用字做正常语素
        "冷水", "冰冷", "寒冷", "冷冻", "冷淡", "冷静",
        "久了", "很久", "长久", "永久", "恒久", "许久", "好久", "久久",
        "衣服", "衣柜", "衣衫", "毛巾", "围巾", "头巾",
        "裙子", "裙摆", "裙装",
        "长裙", "短裙", "衣裙", "红裙", "白裙", "黑裙", "蓝裙",
        "裙角", "裙边", "裙裾", "衬裙",
        "淋雨", "琳琅", "灵异", "灵魂", "灵活", "玲珑", "灵感",
        "机灵", "梦里", "梦想", "梦幻", "做梦", "梦中", "梦乡",
        "叮当", "叮嘱", "叮咛", "铃铛",
        "树林", "森林", "就必须", "就可以", "就能", "就要",
        "溜达", "溜走", "溜冰", "滑溜", "扒手", "扒开",
        "拉扯", "拉手", "拉杆", "披衣",
        # 副词性CORE搭配
        "激灵", "猛地", "猛然", "灵机", "灵动", "灵敏", "凌厉", "威猛",
        # 一/起 的高频词组 (C4b配套, 凝聚度被超高频字稀释)
        "一眼", "一下", "一直", "一起", "一般", "一时", "一边",
        "起身", "起来", "一身", "一脸", "万一",
        "其一", "其二", "其三", "其它", "其他", "极其",
        "记忆", "意义", "意思", "用意", "捂住",
        "得意", "得以", "德意志", "得益",
        # 旧 入CORE后的防误切搭配
        "依旧", "旧时", "旧日", "扫把", "拖把", "把手",
        "把这里", "把那里", "把这些", "把那些","急着把","慢慢把","马上把","先把","才把",
        "越来越", "越是","现在是",
        # 是/师/事/意 等做正常语法成分的高频组词
        "他是", "她是", "我是", "你是", "是的", "也是", "就是", "但是",
        "可是", "还是", "要是", "于是", "只是", "总是", "老是", "真是",
        "不是", "那是", "这是", "是啊", "是怎", "是这", "是那", "是谁",
        "介意", "意义", "而已", "惬意",
        "老师", "大师", "医师", "律师", "工程师",
        "故事", "同事", "往事", "心事", "本事", "懂事", "时事",
        "爸爸", "事情",
        # 备注: 以下条目曾为候选, 目前停用(按v6.1.9d约定移出集合外):
        # "“是", "是。”", "尤其是", "“是。”"
    }),
}

# 解包: 各处代码直接用名字引用; 统一改 CONFIG 即全局生效
for _k, _v in CONFIG.items():
    globals()[_k] = _v

# ---------------- 派生配置 (由CONFIG计算, 一般不需手改) ----------------
EXPAND_PUNCT = (EDGE_PUNCT - NO_EXPAND_PUNCT) | set("^&|\\`")

# ==================================================================
# v5.9.23: 边缘常用组词表 (手写种子; 全部为真实词, 直接入可信词组表)
# 注: v6.1.9f/g — 说明性注释统一放在集合【外】, 避免集合内#注释
#     造成"看着加了其实没加"的假象(6.1.9c时代直接事故原因)
# ==================================================================
_PHRASE_MANUAL_COMMENT = """
手写词组条目分两类几何:
锚字在头(P1R/P3R用):  是。”   ← 覆盖 【--是】。" (引号在外)
锚字居中(P3R/P4用):   “是。”  ← 覆盖 【--“是】。" (引号被吞)
锚字在尾(P1L用):      尤其是  ← 覆盖 【--尤其】是
"""

CORE = set()
for v in list(DIGIT_HOMO.values()) + list(EXTRA_WORDS.values()):
    CORE.update(v)
CORE.update(SPECIAL_SYMBOLS)

SUPP = set(SUPPLEMENT_STR)

try:
    CUTOFF_SET = ((homophone.non_pinyin_chars(AD_PINYINS, pool=homophone.COMMON_3500)
                   | CUTOFF_EXTRA) - CORE - SUPP)
    CUTOFF_FROM = f"常用字内反选({len(AD_PINYINS)}读音白名单外)"
except (ImportError, AttributeError):
    CUTOFF_SET = (set(re.findall(r'[^\[\]]', CUTOFF_CHARS)) | CUTOFF_EXTRA
                  ) if CUTOFF_CHARS.strip('[]') else set(CUTOFF_EXTRA)
    CUTOFF_FROM = "v5.9.18手写表+EXTRA"

# 遗留自统计表 (v5.9.23扩展保护 + C4b语法字切割; 不进词组切割表)
EDGE_COMMON_BIGRAMS = set(EDGE_BIGRAM_MANUAL) if EDGE_BIGRAM_USE_MANUAL else set()

# ==================================================================
# 可信词组表 PHRASES (P1L/P1R/P2L/P2R/P2LR/P3L/P3R/P4/C2/C5/扩展拦截 共用)
# ==================================================================
PHRASES = set()

# v5.9.18: 白名单排除
_CN_NUM_0_100 = r'(?:一百|零|[二三四五六七八九]十[一二三四五六七八九]?|十[一二三四五六七八九]?|[一二三四五六七八九])'
_EXCLUDE_PATTERNS = [
    re.compile(r'^\s+$'),
    re.compile(r'^[（(]' + _CN_NUM_0_100 + r'[)）]$'),
]


def _should_exclude(ad_text):
    for pat in _EXCLUDE_PATTERNS:
        if pat.match(ad_text):
            return True
    return False


def is_strong(ch):
    if '\u4e00' <= ch <= '\u9fff':
        return ch in CORE or ch in SUPP
    if ch in CORE or ch in SUPP:
        return True
    o = ord(ch)
    if any(lo <= o <= hi for lo, hi in NUM_RANGES):
        return True
    return unicodedata.category(ch) in ('No', 'Nl')


def is_cjk(ch):
    return ('\u4e00' <= ch <= '\u9fff' or '\u3400' <= ch <= '\u4dbf'
            or '\u3040' <= ch <= '\u30ff' or '\uac00' <= ch <= '\ud7af')


def is_normal_cjk(ch):
    if not is_cjk(ch):
        return False
    if ch in CORE or ch in SUPP or ch in PLAIN_NUMERALS:
        return False
    return True


def is_foreign_alpha(ch):
    if is_cjk(ch):
        return False
    if 'a' <= ch <= 'z' or 'A' <= ch <= 'Z':
        return False
    return unicodedata.category(ch)[0] == 'L'


def is_expandable(ch):
    if 'a' <= ch <= 'z' or 'A' <= ch <= 'Z':
        return True
    if ch in ZERO_WIDTH:
        return True
    if ch in EXPAND_PUNCT:
        return True
    if is_strong(ch):
        return True
    if is_foreign_alpha(ch):
        return True
    cat = unicodedata.category(ch)
    return cat == 'Cf' or cat[0] == 'S'


def _is_dol(ch):
    if ch in "0123456789":
        return True
    if 'a' <= ch <= 'z' or 'A' <= ch <= 'Z':
        return True
    if is_foreign_alpha(ch):
        return True
    return False


# ==================================================================
# v6.1.4: 尾吸收 — 广告边缘的字母/数字/隐形字符串
# ==================================================================
def _absorbable(ch):
    """可吸收字符: ASCII字母/数字/外文字母/隐形格式字符。"""
    if ch in "0123456789":
        return True
    if 'a' <= ch <= 'z' or 'A' <= ch <= 'Z':
        return True
    if is_foreign_alpha(ch):
        return True
    if ch in ZERO_WIDTH or unicodedata.category(ch) == 'Cf':
        return True
    return False


def _absorb_edge_run(line, ns, ne, n, no_regrow, side, cap=EDGE_ABSORB_CAP):
    """v6.1.4: 从span边缘向外吸收连续字母数字串。
    空白仅在"其后仍跟可吸收字符"时一并吸收;
    遇截断字/正常汉字/CJK标点/强CJK字/no_regrow位置 即停。
    返回 (新ns, 新ne, 吸收文本)。"""
    if not EDGE_ABSORB_ENABLE:
        return ns, ne, ""
    pulled = []
    if side == 'R':
        i = ne
        while len(pulled) < cap and i < n:
            ch = line[i]
            if ch.isspace():
                j = i + 1
                while j < n and line[j].isspace():
                    j += 1
                if (j < n and _absorbable(line[j])
                        and line[j] not in CUTOFF_SET and j not in no_regrow):
                    pulled.append(line[i:j])
                    i = j
                    continue
                break
            if _absorbable(ch) and ch not in CUTOFF_SET and i not in no_regrow:
                pulled.append(ch)
                i += 1
                continue
            break
        return ns, i, ''.join(pulled)
    else:
        i = ns
        while len(pulled) < cap and i > 0:
            ch = line[i - 1]
            if ch.isspace():
                j = i - 1
                while j > 0 and line[j - 1].isspace():
                    j -= 1
                if (j > 0 and _absorbable(line[j - 1])
                        and line[j - 1] not in CUTOFF_SET
                        and (j - 1) not in no_regrow):
                    pulled.insert(0, line[j:i])
                    i = j
                    continue
                break
            if _absorbable(ch) and ch not in CUTOFF_SET and (i - 1) not in no_regrow:
                pulled.insert(0, ch)
                i -= 1
                continue
            break
        return i, ne, ''.join(pulled)


def _edge_bigram_expand_block(ch, inner, bigram):
    """v5.9.23 扩展保护: 被拉入的CORE/SUPP字与内侧边缘字成常用词、
    且内侧非强字符(链条不连续)时拒绝拉入。"""
    if ch not in CORE and ch not in SUPP:
        return False
    if is_strong(inner) or inner in CORE or inner in SUPP:
        return False
    return bigram in EDGE_COMMON_BIGRAMS


# ==================================================================
# 扩展端词组一致性拦截
# ==================================================================
def _expand_block_left(line, ns):
    """左扩展拒绝: 拉入字 line[ns-1] 是某可信词组的【尾】(介意|意⁤𝕜) → 拒拉。"""
    for k in range(2, PHRASE_MAX_LEN + 1):
        st = ns - k
        if st < 0:
            break
        if line[st:ns] in PHRASES:
            return True
    return False


def _expand_block_right(line, ne):
    """右扩展拒绝: 拉入字 line[ne] 是某可信词组的【头】(伊|莎) → 拒拉。"""
    for k in range(2, PHRASE_MAX_LEN + 1):
        bg = line[ne:ne + k]
        if len(bg) < k:
            break
        if bg in PHRASES:
            return True
    return False


# ==================================================================
# 迭代式边缘收缩
# (v6.1.9g: +P4角组合切割; v6.1.9f: +P3完整词组跨边缘切割;
#  v6.1.9e: P2泛化多字词组; v6.1.7: +P2跨广告词组切割)
# ==================================================================
def _edge_word_shrink(line, s, e, region_idx):
    """返回 (ns, ne, cutpos): cutpos = 被收缩切掉的绝对位置集(no_regrow)"""
    n = len(line)
    ns, ne = s, e

    def _strong(ch):
        return ch in CORE or ch in SUPP or is_strong(ch)

    def _adish(ch):
        if _strong(ch):
            return True
        if is_foreign_alpha(ch):
            return True
        return ('a' <= ch <= 'z') or ('A' <= ch <= 'Z')

    for _round in range(10):
        changed = False

        # ---- A. 常规正常汉字收缩 ----
        while ne - ns > 1 and is_normal_cjk(line[ns]) and ns not in region_idx:
            ns += 1; changed = True
        while ne - ns > 1 and is_normal_cjk(line[ne - 1]) and (ne - 1) not in region_idx:
            ne -= 1; changed = True

        # ---- B. 边缘中文标点 / 空白剥离 ----
        if EDGE_WORD_PUNCT_SHRINK:
            while (ne - ns > 2 and line[ne - 1] in CJK_TEXT_PUNCT
                   and (ne - 1) not in region_idx):
                ne -= 1; changed = True
            while (ne - ns > 2 and line[ns] in CJK_TEXT_PUNCT
                   and ns not in region_idx):
                ns += 1; changed = True
            while (ne - ns > 2 and line[ne - 1].isspace()
                   and ne - 2 >= ns and _adish(line[ne - 2])):
                ne -= 1; changed = True
            while (ne - ns > 2 and line[ns].isspace()
                   and ns + 1 < ne and _adish(line[ns + 1])):
                ns += 1; changed = True
            if changed:
                continue

        if not EDGE_WORD_CUT_ENABLE:
            break
        strong_cls = CORE | SUPP
        cut = False

        # ---- C2. 叠字广告头 (守卫: 外侧字须在原始span之外) ----
        if (not cut and ns - 2 >= 0 and ns not in region_idx
                and ns - 1 < s
                and line[ns] in strong_cls and line[ns - 1] == line[ns]
                and ns + 1 < ne and not _strong(line[ns + 1])
                and line[ns - 2:ns] in PHRASES):
            ns += 1; cut = True
        if (not cut and ne < n - 1 and (ne - 1) not in region_idx
                and ne - 1 >= e
                and line[ne - 1] in strong_cls and line[ne] == line[ne - 1]
                and ne - 2 >= ns and not _strong(line[ne - 2])
                and line[ne + 1:ne + 3] in PHRASES):
            ne -= 1; cut = True

        # ---- P1L. 跨词组切割(左): 可信词组以边缘字结尾 (激灵|灵, 介意|意) ----
        if (not cut and ns - 1 >= 0 and line[ns] in strong_cls
                and '\u4e00' <= line[ns] <= '\u9fff'):
            for k in range(2, PHRASE_MAX_LEN + 1):
                st = ns + 1 - k
                if st < 0:
                    break
                if line[st:ns + 1] in PHRASES:
                    ns += 1; cut = True; break

        # ---- P1R. 跨词组切割(右): 可信词组以边缘字开头 (琉|伊莎, 猛地|猛) ----
        if (not cut and ne < n and line[ne - 1] in strong_cls
                and '\u4e00' <= line[ne - 1] <= '\u9fff'):
            for k in range(2, PHRASE_MAX_LEN + 1):
                bg = line[ne - 1:ne - 1 + k]
                if len(bg) < k:
                    break
                if bg in PHRASES:
                    ne -= 1; cut = True; break

        # ---- P2R. 跨广告词组切割(右): 外侧前缀|【--内侧后缀】 ----
        # v6.1.9e: 泛化到多字词组 — 外侧i字 + 内侧右端j字 (i+j=词长≤6)精确匹配
        # 2字: a|【--b】(旧行为) 4字: ab|【--cd】/ a|【--bcd】/ abc|【--d】
        if not cut and ne - ns > 1:
            hit = 0
            for L in range(PHRASE_MAX_LEN, 1, -1):  # 优先长词组(证据最强)
                for i in range(1, L):
                    j = L - i  # 内侧切出字数
                    if ns - i < 0 or ne - j <= ns:
                        continue
                    seg_in = line[ne - j:ne]
                    if not all('\u4e00' <= c <= '\u9fff' and c in strong_cls
                               for c in seg_in):
                        continue
                    if line[ns - i:ns] + seg_in in PHRASES:
                        hit = j
                        break
                if hit:
                    ne -= hit; cut = True
                    break

        # ---- P2L. 跨广告词组切割(左): 【内侧前缀--】|外侧后缀 ----
        if not cut and ne - ns > 1:
            hit = 0
            for L in range(PHRASE_MAX_LEN, 1, -1):
                for i in range(1, L):
                    j = L - i
                    if ne + i > n or ns + j >= ne:
                        continue
                    seg_in = line[ns:ns + j]
                    if not all('\u4e00' <= c <= '\u9fff' and c in strong_cls
                               for c in seg_in):
                        continue
                    if seg_in + line[ne:ne + i] in PHRASES:
                        hit = j
                        break
                if hit:
                    ns += hit; cut = True
                    break

        # ---- P2LR. 跨广告整词切割: 【内侧头--内侧尾】 ----
        if not cut and ne - ns > 2:
            hit = (0, 0)
            for L in range(PHRASE_MAX_LEN, 1, -1):
                for jl in range(1, L):
                    jr = L - jl
                    if ns + jl + jr >= ne:  # 切完须剩≥1字
                        continue
                    head = line[ns:ns + jl]
                    tail = line[ne - jr:ne]
                    if not all('\u4e00' <= c <= '\u9fff' and c in strong_cls
                               for c in head + tail):
                        continue
                    if any(p in region_idx for p in range(ns, ns + jl)) or \
                       any(p in region_idx for p in range(ne - jr, ne)):
                        continue
                    if head + tail in PHRASES:
                        hit = (jl, jr)
                        break
                if hit != (0, 0):
                    ns += hit[0]; ne -= hit[1]; cut = True
                    break

        # ---- P3R. 完整词组跨右边缘切割 (v6.1.9f) ----
        # 供"锚字居中、两侧均有上下文"的条目(如"“是。”"):
        # 广告侧上下文在span内, 正文侧上下文在span外,
        # 窗口跨右边缘且整串与PHRASES精确命中 → 只切锚字1字。
        # 窗口必须覆盖锚字(start+L ≥ ne), 否则跳过; 行尾截断即停。
        if (not cut and ns < ne and (ne - 1) not in region_idx
                and line[ne - 1] in strong_cls
                and '\u4e00' <= line[ne - 1] <= '\u9fff'):
            for start in range(max(ns, ne - PHRASE_MAX_LEN + 1), ne):
                for L in range(2, PHRASE_MAX_LEN + 1):
                    if start + L <= ne - 1:  # 窗口未覆盖锚字位置
                        continue
                    seg = line[start:start + L]
                    if len(seg) < L:  # 行尾截断
                        break
                    if seg in PHRASES:
                        ne -= 1
                        cut = True
                        break
                if cut:
                    break

        # ---- P3L. 完整词组跨左边缘切割 (v6.1.9f) ----
        if (not cut and ns < ne and ns not in region_idx
                and line[ns] in strong_cls
                and '\u4e00' <= line[ns] <= '\u9fff'):
            for start in range(max(0, ns - PHRASE_MAX_LEN + 1), ns + 1):
                for L in range(2, PHRASE_MAX_LEN + 1):
                    if start + L <= ns:  # 窗口未覆盖锚字位置
                        continue
                    seg = line[start:start + L]
                    if len(seg) < L:
                        break
                    if seg in PHRASES:
                        ns += 1
                        cut = True
                        break
                if cut:
                    break

        # ---- P4. 角组合切割 (v6.1.9g): 词组任意位置被插广告的统一解 ----
        # 组合 = line[ns-i1:ns](左外侧) + line[ns:ns+j1](左内侧)
        #      + line[ne-j2:ne](右内侧) + line[ne:ne+i2](右外侧)
        # i1+j1+j2+i2=词长L∈[2,PHRASE_MAX_LEN], j1+j2≥1(有内侧可切),
        # j1+j2≤span长(切出不得超过span), 整串∈PHRASES → 切出内侧部分。
        # 覆盖: P1L/P1R/P2L/P2R/P2LR/P3L/P3R 全部旧几何
        #     + 新增 半截吞入(B2: AB【▲C】D) / 含正常字劈开(B1': 尤【▲其是】)
        #     / 左片吞入(B3': 【A▲】BCD) / 两侧各吞(B4: A【B▲C】D)。
        # 守卫: ①切出字须为汉字∪中文标点(词组表含"“是。”"类,
        #       且正常字只会以"内部"身份被切, 整串精确命中即完整特征证据)
        #       ②切出位不在region(正则命中位置由正则证据优先, P4不碰;
        #       故P1/P2/P3保留 — 它们对region内锚字仍可启动)
        # 切空由6.1.9b复核兜底, 切掉位置进no_regrow。
        if not cut:
            hit = None
            for L in range(PHRASE_MAX_LEN, 1, -1):  # 优先长词组
                for j1 in range(0, L + 1):
                    for j2 in range(0, L - j1 + 1):
                        if j1 + j2 < 1 or j1 + j2 > ne - ns:
                            continue
                        for i1 in range(0, L - j1 - j2 + 1):
                            i2 = L - j1 - j2 - i1
                            if ns - i1 < 0 or ne + i2 > n:
                                continue
                            seg_cut = line[ns:ns + j1] + line[ne - j2:ne]
                            if not all('\u4e00' <= c <= '\u9fff'
                                       or c in CJK_TEXT_PUNCT for c in seg_cut):
                                continue
                            if any(p in region_idx for p in range(ns, ns + j1)) or \
                               any(p in region_idx for p in range(ne - j2, ne)):
                                continue
                            if (line[ns - i1:ns] + seg_cut
                                    + line[ne:ne + i2]) in PHRASES:
                                hit = (j1, j2)
                                break
                        if hit:
                            break
                    if hit:
                        break
                if hit:
                    break
            if hit:
                ns += hit[0]
                ne -= hit[1]
                cut = True

        # ---- C4b. 右边缘语法字 (…漪是|不是, …拔遛一|一眼, …ṁı起|身下床) ----
        if (not cut and ne < n and line[ne - 1] in GRAMMAR_RIGHT_CUT
                and is_normal_cjk(line[ne])
                and line[ne - 1:ne + 1] in EDGE_COMMON_BIGRAMS):
            ne -= 1; cut = True

        # ---- C5. 边缘叠词整词切割 ( “爸爸|！) ----
        if (not cut and ns + 1 < ne and ns not in region_idx
                and (ns + 1) not in region_idx
                and line[ns] == line[ns + 1]
                and '\u4e00' <= line[ns] <= '\u9fff'
                and line[ns] in strong_cls
                and line[ns:ns + 2] in PHRASES
                and (ns - 1 < 0 or line[ns - 1] in CJK_TEXT_PUNCT
                     or is_normal_cjk(line[ns - 1]))):
            ns += 2; cut = True
        if (not cut and ne - 2 >= ns and (ne - 1) not in region_idx
                and (ne - 2) not in region_idx
                and line[ne - 1] == line[ne - 2]
                and '\u4e00' <= line[ne - 1] <= '\u9fff'
                and line[ne - 1] in strong_cls
                and line[ne - 2:ne] in PHRASES
                and (ne >= n or line[ne] in CJK_TEXT_PUNCT
                     or is_normal_cjk(line[ne]))):
            ne -= 2; cut = True

        # ---- C4. 句首虚词 (，是|洛丝…) ----
        if (not cut and ns - 1 >= 0 and ns not in region_idx
                and line[ns] in SENTENCE_INITIAL_CUT
                and line[ns - 1] in CJK_TEXT_PUNCT
                and ns + 1 < ne and is_normal_cjk(line[ns + 1])):
            ns += 1; cut = True

        if not cut:
            break

    cutpos = set(range(s, ns)) | set(range(ne, e))
    return ns, ne, cutpos


# ---------- 2. 特定正则 ----------
YI_CHARS = r"[漪怡仪椅已乙以衣依亿医]"
YUE_CHARS = r"[玥越阅悦曰鈅钥悅枂栎曱岄閲]"
YUE_CHAR = r"[月]"
YUE_SEP = r"[^a-zA-Z\u4e00-\u9fff]{0,4}"
YUE_SEP01 = r"[^a-zA-Z\u4e00-\u9fff]{0,1}"
QUN_CHARS = r"[群裙宭麇囷箘峮帬君]"
LIAO_CHARS = r"[聊廖翏僚燎潦缭憀療撩寥窷钌漻镽鹩蟟憭]"
LING_CHARS = r"[灵林靈玲令铃鈴凌零龄齡菱苓翎領领岭嶺伶泠綾绫]"
LING_CHAR = r"[灵靈]"
MENG_CHARS = r"[梦夢萌檬蒙猛孟盟懵锰錳朦艨蠓氋]"
MENG_CHAR = r"[梦夢]"
LM_SEP = YUE_SEP
LM_SEP01 = YUE_SEP01

_NO_RN_CLS = r"a-zA-HJ-UWYZ"
_LB_RN_OK = r"(?<![" + _NO_RN_CLS + r"])"
_LA_RN_OK = r"(?![" + _NO_RN_CLS + r"])"
_PY_DIGITS = r"(?:jiu|liu|qun|liao|san|ling|yue|yi|si|wu|qi|ba|er|xer)"


def _rn_pat(core):
    return re.compile(r"(?<![A-Za-z])" + core + r"(?:" + _PY_DIGITS + r")?"
                      + _LA_RN_OK, re.IGNORECASE)


_RN_CORES = [
    "IX", "I" + YUE_SEP + "X", "V" + YUE_SEP + "III", "V" + YUE_SEP + "II",
    "V" + YUE_SEP + "I", "I" + YUE_SEP + "V", "III", "II",
]

REGEX_PATTERNS = [
    re.compile(YUE_CHARS + YUE_SEP + YI_CHARS),
    re.compile(YUE_CHAR + YUE_SEP + YI_CHARS),
    re.compile(r"yue.{0,4}" + YI_CHARS, re.IGNORECASE),
    re.compile(YUE_CHARS + r".{0,4}yi", re.IGNORECASE),
    re.compile(YUE_CHAR + r".{0,3}yi", re.IGNORECASE),
    re.compile(r"y" + YUE_SEP + "u" + YUE_SEP + "e" + YUE_SEP + YI_CHARS,
               re.IGNORECASE),
    re.compile(YUE_CHARS + YUE_SEP + r"y" + YUE_SEP + "i", re.IGNORECASE),
    re.compile(LING_CHARS + LM_SEP + MENG_CHARS),
    re.compile(LING_CHAR + LM_SEP + MENG_CHARS),
    re.compile(r"ling.{0,4}" + MENG_CHARS, re.IGNORECASE),
    re.compile(LING_CHARS + r".{0,4}meng", re.IGNORECASE),
    re.compile(LING_CHAR + r".{0,2}meng", re.IGNORECASE),
    re.compile(r"l" + LM_SEP + "i" + LM_SEP + "n" + LM_SEP + "g"
               + LM_SEP + MENG_CHARS, re.IGNORECASE),
    re.compile(r"l" + LM_SEP + "i" + LM_SEP + "n" + LM_SEP + "g"
               + LM_SEP + "m" + LM_SEP + "e" + LM_SEP + "n" + LM_SEP + "g",
               re.IGNORECASE),
    re.compile(r"q" + YUE_SEP + "u" + YUE_SEP + "n", re.IGNORECASE),
    re.compile(r"." + YUE_SEP01 + "c" + YUE_SEP01 + "o" + YUE_SEP01 + "m",
               re.IGNORECASE),
    re.compile(YUE_CHAR + YUE_SEP + YI_CHARS + YUE_SEP + r"首" + YUE_SEP
               + "发" + YUE_SEP01),
    re.compile(LING_CHAR + LM_SEP + MENG_CHARS + LM_SEP + r"首" + YUE_SEP
               + "发" + YUE_SEP01),
    re.compile(r"首" + YUE_SEP + "发" + YUE_SEP01),
    re.compile(r"小" + YUE_SEP01 + "说" + YUE_SEP01 + "网"),
    re.compile(r"最" + YUE_SEP01 + "新" + YUE_SEP01 + "章" + YUE_SEP01 + "节"),
    re.compile(r"月费群"),
    re.compile(r"[\u3010\u3011\u3014\u3015\uFF08\uFF09\u0028\u0029\u005B\u005D]"
               r"\s*"
               r"[\u96f6\u4e00\u4e8c\u4e09\u56db\u4e94\u516d\u4e03\u4e5d"
               r"\u5341\u767e\u5343\u4e07\u4fe9\u4e24"
               r"\u2460-\u24ff\u2776-\u2793]+"
               r"\s*"
               r"[\u3011\u3015\uFF09\u0029\u005D]"),
    re.compile(QUN_CHARS + YUE_SEP + LIAO_CHARS),
    re.compile(_LB_RN_OK + r"qun" + _LA_RN_OK + r".{0,4}" + LIAO_CHARS,
               re.IGNORECASE),
    re.compile(QUN_CHARS + r".{0,4}" + _LB_RN_OK + r"liao" + _LA_RN_OK,
               re.IGNORECASE),
    re.compile(r"qun.{0,4}liao", re.IGNORECASE),
    re.compile(_LB_RN_OK + r"qun" + _LA_RN_OK, re.IGNORECASE),
    re.compile(_LB_RN_OK + r"liao" + _LA_RN_OK, re.IGNORECASE),
    re.compile(r"er", re.IGNORECASE),
    re.compile(r"(?<![A-Za-z])Xer" + _LA_RN_OK, re.IGNORECASE),
    re.compile(r"ba", re.IGNORECASE),
    re.compile(_LB_RN_OK + r"jiu" + _LA_RN_OK, re.IGNORECASE),
    re.compile(_LB_RN_OK + r"yi" + _LA_RN_OK, re.IGNORECASE),
    re.compile(_LB_RN_OK + r"san" + _LA_RN_OK, re.IGNORECASE),
    re.compile(_LB_RN_OK + r"si" + _LA_RN_OK, re.IGNORECASE),
    re.compile(_LB_RN_OK + r"wu" + _LA_RN_OK, re.IGNORECASE),
    re.compile(_LB_RN_OK + r"liu" + _LA_RN_OK, re.IGNORECASE),
    re.compile(_LB_RN_OK + r"qi" + _LA_RN_OK, re.IGNORECASE),
    *[_rn_pat(c) for c in _RN_CORES],
]

if WHITESPACE_MATCH_ENABLE:
    REGEX_PATTERNS.extend([
        re.compile(r"(?<![\sa-zA-Z]) (?![\sa-zA-Z])"),
        re.compile(r"(?<!\s) (?!\s)"),
    ])


# ---------- 2.5 异体字母骨架折叠 ----------
try:
    from unidecode import unidecode as _ud
    _HAS_UNI = True
except ImportError:
    _HAS_UNI = False

import itertools

_taxi = defaultdict(set)
for tgt, chars in _FOLD_GROUPS.items():
    for ch in chars:
        _taxi[tgt].add(ch)
_order = list(_FOLD_GROUPS)
_FOLD_LETTERS = {}
for tgt in _order:
    for ch in _taxi[tgt]:
        _FOLD_LETTERS.setdefault(ch, []).append(tgt)
_FOLD_CACHE = {}


def _fold_cands(ch):
    if 'a' <= ch <= 'z' or 'A' <= ch <= 'Z':
        return None
    if is_cjk(ch):
        return None
    r = _FOLD_CACHE.get(ch, 0)
    if r == 0:
        if ch in _FOLD_LETTERS:
            r = list(_FOLD_LETTERS[ch])
        elif _HAS_UNI:
            u = _ud(ch)
            r = [u.lower()] if (u.isascii() and u.isalpha()
                                and len(u) == 1) else []
        else:
            r = []
        _FOLD_CACHE[ch] = r
    return r or None


@timed
def normalize_letters(line):
    return ''.join((_fold_cands(c) or [c])[0] for c in line)


def _skeleton_scan(line, regions, region_idx):
    pos_cands = [(i, _fold_cands(c)) for i, c in enumerate(line)
                 if _fold_cands(c)]
    if not pos_cands:
        return [], 0.0
    idx_all = [i for i, _ in pos_cands]
    cands = [c for _, c in pos_cands]
    n_var = 1
    for c in cands:
        n_var *= len(c)
    if n_var <= SKELETON_MAX_VARIANTS:
        combos = itertools.product(*cands)
    else:
        base = [c[0] for c in cands]
        combos = [tuple(base)]
        for j, c in enumerate(cands):
            for alt in c[1:]:
                v = base[:]
                v[j] = alt
                combos.append(tuple(v))
    seen, new_regions, add_score = set(), [], 0.0
    for combo in combos:
        skel = list(line)
        for i, c in zip(idx_all, combo):
            skel[i] = c
        s = ''.join(skel)
        for pat in REGEX_PATTERNS:
            for m in pat.finditer(s):
                a, b = m.span()
                if not any(a <= p < b for p in idx_all):
                    continue
                if (a, b) in seen:
                    continue
                if any(a < re_e and b > re_s for re_s, re_e in regions):
                    continue
                seen.add((a, b))
                new_regions.append((a, b))
                region_idx.update(range(a, b))
                add_score += min(b - a, SCORE_REGEX_MAX)
    return new_regions, add_score


def eff_len(s):
    return len(re.sub(r"\s+", " ", s, flags=re.UNICODE))


# ==================================================================
# ---------- 3. 行级计分 (v6.2.0: 唯一实现, main与API共用) ----------
# ==================================================================
@timed
def score_line_detail(line):
    """唯一计分实现。
    返回 (score, region_idx, regions, detail)。
    detail = {
        regex_hits: [{span, text, disp, points, via?}],   正则命中明细
        char_hits:  [{char, points, type}],               字符贡献明细
        regex_pts / char_pts / plain_pts / punct_pts: float 各项分值
    }
    main流程(line_score)与api_detect()共用, 保证口径一致。"""
    region_idx = set()
    regions = []
    score = 0.0
    seen_spans = set()
    regex_hits = []

    # ---- 正则命中 ----
    for pat in REGEX_PATTERNS:
        for m in pat.finditer(line):
            pts = min(len(m.group()), SCORE_REGEX_MAX)
            score += pts
            regex_hits.append({"span": list(m.span()), "text": m.group(),
                               "disp": _disp_match_text(m.group()),
                               "points": pts})
            sp = m.span()
            if sp not in seen_spans:
                seen_spans.add(sp)
                regions.append(sp)
                region_idx.update(range(*sp))

    # ---- 骨架折叠命中 ----
    s_regions, s_score = _skeleton_scan(line, regions, region_idx)
    regions.extend(s_regions)
    score += s_score
    for a, b in s_regions:
        regex_hits.append({"span": [a, b], "text": line[a:b],
                           "disp": _disp_match_text(line[a:b]),
                           "points": min(b - a, SCORE_REGEX_MAX),
                           "via": "骨架折叠"})

    regex_pts = score  # 此刻score = 正则 + 骨架

    # ---- 字符贡献 ----
    char_hits = []
    char_pts = plain_pts = punct_pts = 0.0
    plain_hits = edge_punct_hits = 0
    seen = set()
    for i, ch in enumerate(line):
        if i in region_idx:
            continue
        if ch in seen:
            continue
        if ch in PLAIN_NUMERALS:
            plain_hits += 1
            if plain_hits <= PLAIN_CAP:
                plain_pts += PLAIN_WEIGHT
                char_hits.append({"char": ch, "points": PLAIN_WEIGHT,
                                  "type": "普通数字"})
            seen.add(ch)
        elif ch in CORE:
            char_pts += SCORE_CORE
            char_hits.append({"char": ch, "points": SCORE_CORE,
                              "type": "CORE广告字"})
            seen.add(ch)
        elif ch in SUPP:
            char_pts += SCORE_SUPP
            char_hits.append({"char": ch, "points": SCORE_SUPP,
                              "type": "SUPP辅助字"})
            seen.add(ch)
        elif is_strong(ch):
            char_pts += SCORE_STRONG
            char_hits.append({"char": ch, "points": SCORE_STRONG,
                              "type": "强字符"})
            seen.add(ch)
        elif ch in EDGE_PUNCT:
            edge_punct_hits += 1
            if edge_punct_hits <= SCORE_EDGE_PUNCT_CAP:
                punct_pts += SCORE_EDGE_PUNCT
                char_hits.append({"char": ch, "points": SCORE_EDGE_PUNCT,
                                  "type": "边缘标点"})
            seen.add(ch)

    score += char_pts + plain_pts + punct_pts

    detail = {
        "regex_hits": regex_hits,
        "char_hits": char_hits,
        "regex_pts": regex_pts,
        "char_pts": char_pts,
        "plain_pts": plain_pts,
        "punct_pts": punct_pts,
    }
    return score, region_idx, regions, detail


def line_score(line):
    """main流程入口 (与api_detect共用score_line_detail, 口径一致)。"""
    score, region_idx, regions, _ = score_line_detail(line)
    return score, region_idx, regions


# ==================================================================
# 一趟统计 = 遗留自统计(扩展保护+C4b) + 凝聚度bigram(切割表)
# ==================================================================
@timed
def build_edge_bigrams(low_data):
    """low_data = [(line, codes, mask)] codes: 0=其他 1=正常汉字 2=CORE/SUPP;
    mask: 正则命中±1。
    返回 (遗留自统计新增数, 凝聚度bigram集)。"""
    do_legacy = EDGE_BIGRAM_ENABLE and EDGE_BIGRAM_AUTO_STAT
    do_coh = EDGE_WORD_CUT_ENABLE
    if not (do_legacy or do_coh):
        return 0, set()
    cnt = defaultdict(int)
    chcnt = defaultdict(int)
    total = 0
    for line, codes, mask in low_data:
        for i in range(len(line) - 1):
            if mask[i] or mask[i + 1]:
                continue
            if codes[i] and codes[i + 1]:
                cnt[line[i:i + 2]] += 1
                chcnt[line[i]] += 1
                chcnt[line[i + 1]] += 1
                total += 1
    added_n = 0
    coh = set()
    for bg, c in cnt.items():
        if c < EDGE_BIGRAM_MIN_FREQ:
            continue
        a, b = bg
        aC = a in CORE or a in SUPP
        bC = b in CORE or b in SUPP
        if not (aC or bC):
            continue
        aN = is_normal_cjk(a)
        bN = is_normal_cjk(b)
        if do_legacy and (aN != bN):
            EDGE_COMMON_BIGRAMS.add(bg)
            added_n += 1
        if do_coh and (aC != bC) and (aN != bN):
            d = chcnt[a] * chcnt[b]
            if d and c * total / d >= PHRASE_COHESION_RATIO:
                coh.add(bg)
    return added_n, coh


@timed
def build_phrases(cohesion_bigrams):
    """可信词组表: ①手写表+MANUAL ②凝聚度bigram"""
    if not EDGE_WORD_CUT_ENABLE:
        return 0
    if EDGE_BIGRAM_USE_MANUAL:
        PHRASES.update(EDGE_BIGRAM_MANUAL)
    PHRASES.update(MANUAL_PHRASES)
    PHRASES.update(cohesion_bigrams)
    return len(PHRASES)


# ---------- 4. 广告片段定位 ----------
@timed
def find_ad_spans(line, region_idx, regions, traces=None, rejects=None):
    """v6.1.9c: traces为列表时收集增量步骤; rejects为列表时记录被拒
    候选片段(收缩后未通过强字/长度复核)及原因。
    二者=None时行为与v6.1.7一致(无观测输出)。"""
    n = len(line)
    if n < 2:
        return [], []
    ad_flags = [False] * n
    edge_flags = [False] * n
    is_norm_cjk_arr = [False] * n
    for i in range(n):
        ch = line[i]
        if is_strong(ch) or i in region_idx:
            ad_flags[i] = True
            edge_flags[i] = True
        elif is_normal_cjk(ch):
            edge_flags[i] = False
            is_norm_cjk_arr[i] = True
        elif ch in EDGE_PUNCT:
            edge_flags[i] = True
        elif ch in ZERO_WIDTH or unicodedata.category(ch) == 'Cf':
            edge_flags[i] = True
        elif ch in "0123456789" or is_foreign_alpha(ch):
            edge_flags[i] = True
        elif ('a' <= ch <= 'z') or ('A' <= ch <= 'Z'):
            edge_flags[i] = True
        else:
            edge_flags[i] = False

    prefix = [0] * (n + 1)
    for i in range(n):
        prefix[i + 1] = prefix[i] + (1 if ad_flags[i] else 0)
    foreign_prefix = [0] * (n + 1)
    for i in range(n):
        foreign_prefix[i + 1] = foreign_prefix[i] + (1 if is_foreign_alpha(line[i]) else 0)

    candidates = []
    for s in range(n):
        if not edge_flags[s]:
            continue
        weak_run = 0
        for e in range(s + 1, min(n, s + CAND_MAX_SPAN) + 1):
            ch = line[e - 1]
            if ch in CUTOFF_SET:
                break
            is_weak = is_normal_cjk(ch) or ch in CJK_TEXT_PUNCT
            if is_weak:
                weak_run += 1
                if weak_run >= 3:
                    break
            else:
                weak_run = 0
            if e - s < 2:
                continue
            if not edge_flags[e - 1]:
                continue
            wl = eff_len(line[s:e])
            if wl > max(SPECIAL_AD_MAX_LEN, NORMAL_AD_MAX_LEN):
                break
            has_regex = any(s < re_end and e > re_start
                            for re_start, re_end in regions)
            foreign_cnt = foreign_prefix[e] - foreign_prefix[s]
            ws = prefix[e] - prefix[s]
            is_special = has_regex or foreign_cnt >= 3
            if is_special:
                min_len, max_len = SPECIAL_AD_MIN_LEN, SPECIAL_AD_MAX_LEN
                min_ws, ratio_thresh = SPECIAL_AD_MIN_WS, SPECIAL_AD_RATIO_THRESH
            else:
                min_len, max_len = NORMAL_AD_MIN_LEN, NORMAL_AD_MAX_LEN
                min_ws, ratio_thresh = NORMAL_AD_MIN_WS, NORMAL_AD_RATIO_THRESH
            if wl > max_len:
                break
            if wl < min_len:
                continue
            if ws >= min_ws and ws >= wl * ratio_thresh:
                candidates.append((s, e, ws, wl))

    candidates.sort(key=lambda x: (-x[2],
                                   -(x[2] * x[2] / x[3] if x[3] > 0 else 0),
                                   x[0]))
    spans = []
    for s, e, ws, wl in candidates:
        if not any(s < pe and e > ps for ps, pe in spans):
            spans.append((s, e))
    # 未被候选覆盖的正则区并入收缩流程
    for rs, re_end in regions:
        if not any(s <= rs and e >= re_end for s, e in spans):
            spans.append((rs, re_end))
    if not spans:
        return [], []

    # ====== 后处理 1: 边界收缩 (死区记录, 不复活) ======
    shrunk_spans = []
    shrink_steps = []  # v6.1.9: 与shrunk_spans平行的增量步骤列表
    no_regrow = set()
    dead_regions = set()
    for s, e in spans:
        ns, ne, cutpos = _edge_word_shrink(line, s, e, region_idx)
        no_regrow |= cutpos
        has_regex_in_span = any(ns <= rs and ne >= re_end
                                for rs, re_end in regions)
        # v6.1.9b: 收缩后强字符复核 —
        # 非特殊span(无正则命中且外文<3)收缩后强字数<NORMAL_AD_MIN_WS
        # 则整体丢弃 (防「意思......」类: 候选期靠边缘强字擦线,
        # 切掉后只剩弱内容的误留)
        special_in_span = has_regex_in_span or \
            (foreign_prefix[ne] - foreign_prefix[ns] >= 3)
        ws_in_span = prefix[ne] - prefix[ns]
        if not special_in_span and ws_in_span < NORMAL_AD_MIN_WS:
            keep = False
            if rejects is not None and len(rejects) < REJECTS_MAX:
                # v6.1.9c: 记录拒因
                rejects.append({"span": [s, e], "text": line[s:e],
                                "after": line[ns:ne],
                                "reason": f"强字复核: 收缩后仅{ws_in_span}个强字"
                                          f"(<{NORMAL_AD_MIN_WS})且无正则/外文证据"})
        else:
            min_keep = (SPAN_MIN_KEEP_WITH_REGEX if has_regex_in_span
                        else SPAN_MIN_KEEP_DEFAULT)
            keep = ne - ns >= min_keep
            if not keep and rejects is not None and len(rejects) < REJECTS_MAX:
                rejects.append({"span": [s, e], "text": line[s:e],
                                "after": line[ns:ne],
                                "reason": f"长度复核: 收缩后剩余{ne - ns}字"
                                          f"<最少保留{min_keep}"
                                          f"(被词组切割/常规收缩切空)"})
        if keep:
            shrunk_spans.append((ns, ne))
            if traces is not None:
                stp = []
                if s < ns:
                    stp.append(f"左切除: -{line[s:ns]}")
                if ne < e:
                    stp.append(f"右切除: -{line[ne:e]}")
                shrink_steps.append(stp)
        for rs, re_end in regions:
            if s <= rs and re_end <= e:
                if keep and ns <= rs and ne >= re_end:
                    continue
                dead_regions.add((rs, re_end))
    spans = shrunk_spans
    if not spans:
        # 全部被切空/被拒 = 全部是误报 → 不回退 regions
        return [], []

    # ====== 后处理 2: 边界扩展 (no_regrow 禁止回拉; 词组一致性拦截) ======
    expanded = []
    expand_logs = []
    expand_steps = []  # v6.1.9: 与expand_logs平行的步骤列表
    for j, (s, e) in enumerate(spans):
        ns, ne = s, e
        if traces is not None:
            steps = list(shrink_steps[j]) if j < len(shrink_steps) else []
        else:
            steps = [f"初始: {line[s:e]}"]
        step_cnt = 0

        # ---- 左扩展 (最多2次) ----
        for _ in range(2):
            if ns <= 0 or line[ns - 1] in CUTOFF_SET:
                break
            ch = line[ns - 1]
            if (ns - 1) in region_idx:
                ns -= 1
                step_cnt += 1
                steps.append(f"左扩展: +{line[ns]}")
                continue
            if (ns - 1) in no_regrow:
                break
            if EDGE_WORD_CUT_ENABLE and _expand_block_left(line, ns):
                break
            if _is_dol(ch):
                if ns - 2 >= 0 and _is_dol(line[ns - 2]):
                    break
                ns -= 1
                step_cnt += 1
                steps.append(f"左扩展: +{ch}")
                continue
            if ch in NO_EXPAND_PUNCT:
                if ns - 2 >= 0 and line[ns - 2] not in CUTOFF_SET:
                    next_ch = line[ns - 2]
                    if (ns - 2) in region_idx or is_expandable(next_ch):
                        if _is_dol(next_ch) and (ns - 2) not in region_idx:
                            if ns - 3 >= 0 and _is_dol(line[ns - 3]):
                                break
                        ns -= 2
                        step_cnt += 1
                        steps.append(f"左扩展: +{next_ch}{ch}")
                        continue
                break
            if is_expandable(ch):
                if (EDGE_BIGRAM_ENABLE and EDGE_BIGRAM_EXPAND_BLOCK
                        and (ch in CORE or ch in SUPP) and ns < ne):
                    inner = line[ns]
                    if _edge_bigram_expand_block(ch, inner, line[ns - 1:ns + 1]):
                        break
                ns -= 1
                step_cnt += 1
                steps.append(f"左扩展: +{ch}")
            else:
                break

        # ---- 右扩展 (最多2次) ----
        for _ in range(2):
            if ne >= n or line[ne] in CUTOFF_SET:
                break
            ch = line[ne]
            if ne in region_idx:
                ne += 1
                step_cnt += 1
                steps.append(f"右扩展: +{line[ne - 1]}")
                continue
            if ne in no_regrow:
                break
            if EDGE_WORD_CUT_ENABLE and _expand_block_right(line, ne):
                break
            if _is_dol(ch):
                if ne + 1 < n and _is_dol(line[ne + 1]):
                    break
                ne += 1
                step_cnt += 1
                steps.append(f"右扩展: +{ch}")
                continue
            if ch in NO_EXPAND_PUNCT:
                if ne + 1 < n and line[ne + 1] not in CUTOFF_SET:
                    next_ch = line[ne + 1]
                    if (ne + 1) in region_idx or is_expandable(next_ch):
                        if _is_dol(next_ch) and (ne + 1) not in region_idx:
                            if ne + 2 < n and _is_dol(line[ne + 2]):
                                break
                        ne += 2
                        step_cnt += 1
                        steps.append(f"右扩展: +{ch}{next_ch}")
                        continue
                break
            if is_expandable(ch):
                if (EDGE_BIGRAM_ENABLE and EDGE_BIGRAM_EXPAND_BLOCK
                        and (ch in CORE or ch in SUPP) and ne > ns):
                    inner = line[ne - 1]
                    if _edge_bigram_expand_block(ch, inner, line[ne - 1:ne + 1]):
                        break
                ne += 1
                step_cnt += 1
                steps.append(f"右扩展: +{ch}")
            else:
                break

        # ---- v6.1.4: 尾吸收 (广告边缘的字母/数字/隐形串; 双向) ----
        ns2, ne2, txt = _absorb_edge_run(line, ns, ne, n, no_regrow, 'L')
        if txt:
            ns, ne = ns2, ne2
            steps.append(f"尾吸收L: +{txt}")
        ns2, ne2, txt = _absorb_edge_run(line, ns, ne, n, no_regrow, 'R')
        if txt:
            ns, ne = ns2, ne2
            steps.append(f"尾吸收R: +{txt}")

        expanded.append((ns, ne))
        expand_logs.append("; ".join(steps))
        expand_steps.append(steps)

    if not expanded:
        return [], []

    # 按起点排序后用重建法合并重叠span (v6.1.9a: 修复删除式合并残留bug)
    expanded.sort(key=lambda x: x[0])
    order = sorted(range(len(expanded)), key=lambda i: expanded[i][0])
    m2 = [expanded[i] for i in order]
    l2 = [expand_logs[i] for i in order]
    s2 = [expand_steps[i] for i in order]
    nm, nl, ns_ = [m2[0]], [l2[0]], [s2[0]]
    for i in range(1, len(m2)):
        cs, ce = m2[i]
        ps, pe = nm[-1]
        if cs <= pe:
            nm[-1] = (ps, max(pe, ce))
            nl[-1] += " & " + l2[i]
            ns_[-1] = ns_[-1] + s2[i]
        else:
            nm.append((cs, ce))
            nl.append(l2[i])
            ns_.append(s2[i])
    merged, merged_logs, merged_steps = nm, nl, ns_

    # 兜底正则跳过死区
    for rs, re_end in regions:
        if (rs, re_end) in dead_regions:
            continue
        if not any(s <= rs and e >= re_end for s, e in merged):
            merged.append((rs, re_end))
            merged_logs.append(f"兜底正则: {line[rs:re_end]}")
            merged_steps.append([f"兜底: +{line[rs:re_end]}"])

    combined = list(zip(merged, merged_logs, merged_steps))
    combined.sort(key=lambda x: x[0][0])
    nm, nl, ns_ = [combined[0][0]], [combined[0][1]], [combined[0][2]]
    for (cs, ce), log, stp in combined[1:]:
        ps, pe = nm[-1]
        if cs <= pe:
            nm[-1] = (ps, max(pe, ce))
            nl[-1] += " & " + log
            ns_[-1] = ns_[-1] + stp
        else:
            nm.append((cs, ce))
            nl.append(log)
            ns_.append(stp)
    merged, merged_logs, merged_steps = nm, nl, ns_

    if traces is not None:
        traces.extend(merged_steps)
    return merged, merged_logs


# ---------- 5. 显示与高亮 ----------
def show_invisible(s):
    replacements = [
        ("\u200b", "\u200b\u3010ZWSP\u3011"),
        ("\u200c", "\u200c\u3010ZWNJ\u3011"),
        ("\u200d", "\u200d\u3010ZWJ\u3011"),
        ("\ufeff", "\ufeff\u3010BOM\u3011"),
        ("\u2060", "\u2060\u3010WJ\u3011"),
        ("\u202e", "\u202e\u3010RTLO\u3011"),
        ("\u202c", "\u202c\u3010POP\u3011"),
        ("\u202a", "\u202a\u3010LTR\u3011"),
        ("\u202b", "\u202b\u3010RTL\u3011"),
        ("\u202d", "\u202d\u3010LTRO\u3011"),
    ]
    for old, new in replacements:
        s = s.replace(old, new)
    return s


def highlight(line, spans):
    if not spans:
        return line
    out, pos = [], 0
    for s, e in spans:
        out.append(show_invisible(line[pos:s]))
        out.append("`" + show_invisible(line[s:e]) + "`")
        pos = e
    out.append(show_invisible(line[pos:]))
    return "".join(out)


def _disp_match_text(s):
    """把匹配文本转成可视形式: 空格/制表/零宽与隐形字符显示为可见符号。
    用于GUI明细列表, 避免空白命中显示成「」看似为空。"""
    if not s:
        return "∅(空)"
    out = []
    for ch in s:
        o = ord(ch)
        if ch == ' ':
            out.append('␣')
        elif ch == '\u3000':
            out.append('␣全')
        elif ch == '\t':
            out.append('⇥')
        elif ch in ZERO_WIDTH or unicodedata.category(ch) == 'Cf':
            out.append(f"⟨U+{o:04X}⟩")
        else:
            out.append(ch)
    return ''.join(out)


# ---------- 6. 主流程 ----------
def main():
    print(f"AdCleaner v{SCANNER_VERSION}")
    txts = sorted(glob.glob(os.path.join(BASE, "*.txt")))
    if not txts:
        print("目录下未找到txt文件:", BASE)
        return
    file_lines = []
    for path in txts:
        with open(path, "r", encoding="utf-8", errors="ignore") as f:
            file_lines.append(f.readlines())

    # ============ Pass A: 单趟字符分类 + 自统计 + 凝聚度 ============
    need_pass_a = ((EDGE_BIGRAM_ENABLE and EDGE_BIGRAM_AUTO_STAT)
                   or EDGE_WORD_CUT_ENABLE)
    added_n = 0
    phrase_cnt = 0
    line_scores_cache = None
    if need_pass_a:
        all_lines = [ln.rstrip("\r\n") for fl in file_lines for ln in fl]
        low_data, cache = [], []
        for ln in all_lines:
            sc, _, regions = line_score(ln)
            cache.append(sc)
            if sc < SUSPECT_THRESHOLD:
                mask = bytearray(len(ln))
                for rs, re_ in regions:
                    for p in range(max(0, rs - 1), min(len(ln), re_ + 1)):
                        mask[p] = 1
                codes = bytes(
                    2 if (ch in CORE or ch in SUPP)
                    else (1 if is_normal_cjk(ch) else 0)
                    for ch in ln)
                low_data.append((ln, codes, mask))
        added_n, coh = build_edge_bigrams(low_data)
        phrase_cnt = build_phrases(coh)
        line_scores_cache = cache

    md = [
        f"# 小说广告混淆扫描报告 (v{SCANNER_VERSION})\n",
        f"- **扫描器版本**: v{SCANNER_VERSION}",
        f"- 扫描时间: {datetime.datetime.now():%Y-%m-%d %H:%M:%S}",
        f"- 扫描目录: `{BASE}`",
        f"- 扫描文件数: {len(txts)}",
        f"- **截断字来源(v5.9.19)**: {CUTOFF_FROM}，共 {len(CUTOFF_SET)} 字",
        f"- **异体字母折叠(v5.9.21)**: {'启用' if _HAS_UNI else '未安装unidecode,手写组仍生效'}",
        f"- **固定词组切割(v6.1.7)**: "
        f"{'启用' if EDGE_WORD_CUT_ENABLE else '关闭'}"
        f" (可信词组表={phrase_cnt}条, no_regrow=开, 死区不复活=开, "
        f"尾吸收={'开/每侧≤'+str(EDGE_ABSORB_CAP)+'字' if EDGE_ABSORB_ENABLE else '关'}, "
        f"C4b语法字={{{''.join(sorted(GRAMMAR_RIGHT_CUT))}}})",
        f"- **遗留组词表**: 手写 {len(EDGE_BIGRAM_MANUAL) if EDGE_BIGRAM_USE_MANUAL else 0} 条 "
        f"+ 自统计新增 {added_n} 条 = {len(EDGE_COMMON_BIGRAMS)} 条 "
        f"(扩展保护 + C4b语法字切割用)\n",
        f"## 判定规则(v{SCANNER_VERSION})",
        f"- **怀疑行**: 广告字符累计计分 **≥ {SUSPECT_THRESHOLD}**",
        f" **动态阈值**: 含正则命中或含≥3个外文字母时，有效长度 "
        f"**{SPECIAL_AD_MIN_LEN}~{SPECIAL_AD_MAX_LEN}**，"
        f"强字符 **≥{SPECIAL_AD_MIN_WS} 且占比≥{SPECIAL_AD_RATIO_THRESH * 100:.0f}%**；"
        f"否则长度 **{NORMAL_AD_MIN_LEN}~{NORMAL_AD_MAX_LEN}**，"
        f"强字符 **≥{NORMAL_AD_MIN_WS} 且占比≥{NORMAL_AD_RATIO_THRESH * 100:.0f}%**",
        "- **迭代式边界收缩**: A常规收缩 → B标点/空白剥离 → C2叠字广告头 → "
        "P1L跨词组切割(词组以边缘字结尾) → "
        "P1R跨词组切割(词组以边缘字开头) → "
        "P2R跨广告词组切割(a【--b】, v6.1.9e泛化多字) → "
        "P2L跨广告词组切割(【a--】b) → "
        "P2LR跨广告整词切割(【a--b】) → "
        "P3R/P3L完整词组跨边缘切割(v6.1.9f, 锚字居中条目如“是。”; 整串精确命中才切) → "
        "P4角组合切割(v6.1.9g, 词组任意位置被插广告的四段组合统一解: "
        "半截吞入/含正常字劈开/左片吞入/两侧各吞; 切出字=汉字∪中文标点且不在region) → "
        "C4b右边缘语法字 → C5叠词整词 → C4句首虚词",
        f"- **v6.2.0 配置统一**: 全部可调参数(计分权重/阈值/开关/字符表)"
        f"集中到CONFIG字典; 计分实现唯一化(score_line_detail), "
        f"main与API共用, 消除两处重复计分逻辑",
        f"- **v6.1.9g P4角组合切割**: 词组2~6字任意缝隙被插广告的统一解 — "
        "组合=左外侧+左内侧+右内侧+右外侧(和=词长), 整串∈PHRASES精确命中才切内侧; "
        "切出字放宽为汉字∪中文标点(修B1'含正常字漏切), 切出位不在region(正则证据优先); "
        "旧规则全保留(P4对region内锚字不启动), 零回归",
        "- **v6.1.9f P3完整词组跨边缘切割**: 锚字居中、两侧均有上下文的条目"
        "(如“是。”): 广告侧上下文在span内+正文侧在span外, 窗口跨边缘且整串命中→只切锚字",
        "- **v6.1.9c**: 收缩后强字符复核(非特殊span收缩后强字<"
        f"{NORMAL_AD_MIN_WS}整体丢弃)"
        "+ 被拒片段记录(rejects)供GUI解释",
        "- **v6.1.9a**: 修复span合并段残留死代码导致的IndexError",
        "- **v6.1.9**: 阶段演变为增量步骤(左切除:-x/左扩展:+x/尾吸收:+x), 不再输出整段文本",
        "- **v6.1.8**: 外部API(api_init/api_detect); 空白命中可视化(␣/⟨U+xxxx⟩)",
        "- **v6.1.7 P2跨广告词组切割**: 词组ab被广告从中劈开时"
        "(a【--b】/【a--】b/【a--b】), 凭PHRASES精确匹配切出被吞的词字",
        "- **v6.1.5**: 旧入CORE(jiu=9); 起入C4b语法字集(起身/起来凝聚度被字频稀释)",
        "- **v6.1.4 尾吸收**: 扩展后吸收边缘连续字母/数字/隐形字符串"
        f"(每侧≤{EDGE_ABSORB_CAP}字, 含其间空白); 强CJK字/标点/正常汉字/no_regrow不碰",
        "- **v6.1.3 死区不复活**: 收缩切空span覆盖的正则区记入死区, 不再回退/兜底复活",
        "- **可信词组表**: 手写真实词 ∪ 凝聚度bigram(R≥"
        f"{PHRASE_COHESION_RATIO}); 的意/思了 等跨词拼接因R≈1被排除",
        "- **no_regrow 位置记忆**: 收缩切掉的位置扩展禁止回拉",
        "- **边界扩展**: 最多2字符; 正则命中位置无条件扩展; "
        "拉入字是可信词组尾/头则拒绝",
        f"- **绝对截断字**: 来源 {CUTOFF_FROM}，共 {len(CUTOFF_SET)} 字",
        "- **自统计防污染**: 低分行的正则命中区间(±1)不参与统计",
        "- **骨架折叠(v5.9.21)** / **罗马数字token(v5.9.22)** / **桥接扩展** / "
        "**数字字母边界** / **白名单排除(v5.9.18)** / **正则兜底(跳过死区)** 同前版\n",
        "---\n",
    ]

    t_susp = t_ad = t_lines = 0
    all_ads_data = []
    idx = 0
    for path, lines in zip(txts, file_lines):
        n_lines = len(lines)
        t_lines += n_lines
        records = []
        for no, raw in enumerate(lines, 1):
            line = raw.rstrip("\r\n")
            if line_scores_cache is not None:
                score = line_scores_cache[idx]
                idx += 1
            else:
                score, _, _ = line_score(line)
            if score >= SUSPECT_THRESHOLD:
                score, region_idx, regions = line_score(line)
                spans, logs = find_ad_spans(line, region_idx, regions)
                filtered_spans = []
                filtered_logs = []
                for i, (s, e) in enumerate(spans):
                    ad_text = line[s:e]
                    if not _should_exclude(ad_text):
                        filtered_spans.append((s, e))
                        filtered_logs.append(logs[i])
                if filtered_spans:
                    records.append((no, line, filtered_spans, score))
                    for i, (s, e) in enumerate(filtered_spans):
                        all_ads_data.append({
                            "scanner_version": SCANNER_VERSION,
                            "line_number": no,
                            "line_content": line,
                            "ad_text": line[s:e],
                            "span": [s, e],
                            "detect_reason": filtered_logs[i]
                        })
        n_ad = sum(len(sp) for _, _, sp, _ in records)
        t_susp += len(records)
        t_ad += n_ad
        avg = (
            sum(eff_len(line[s:e]) for _, line, sp, _ in records for s, e in sp)
            / n_ad if n_ad else 0
        )
        md.append(f"## 文件: {os.path.basename(path)}\n")
        md.append("| 指标 | 数值 |\n|---|---|")
        md.append(f"| 总行数 | {n_lines} |")
        md.append(f"| 怀疑行数 | {len(records)} |")
        md.append(f"| 广告文本片段数 | {n_ad} |")
        md.append(f"| 广告文本平均有效长度 | {avg:.1f} 字符 |\n")
        if records:
            md.append("| 行号 | 广告文本长度 | 计分 | 内容（高亮标记） |")
            md.append("|---|---|---|---|")
            for no, line, spans, score in records:
                hl = highlight(line, spans).replace("|", "\\|")
                lens = ",".join(f"{eff_len(line[s:e])}" for s, e in spans) or "-"
                md.append(f"| {no} | {lens} | {score:g} | {hl} |")
        else:
            md.append("未发现怀疑行。")
        md.append("")

    md += [
        "---\n",
        "## 总体统计\n",
        "| 指标 | 数值 |\n|---|---|",
        f"| 扫描器版本 | v{SCANNER_VERSION} |",
        f"| 扫描文件数 | {len(txts)} |",
        f"| 扫描总行数 | {t_lines} |",
        f"| 怀疑行总数 | {t_susp} |",
        f"| 广告文本片段总数 | {t_ad} |",
        f"| 遗留组词表(扩展保护+C4b) | {len(EDGE_COMMON_BIGRAMS)} |",
        f"| 可信词组表(切割用) | {phrase_cnt} |",
    ]

    report_path = os.path.join(BASE, "ad_report.md")
    with open(report_path, "w", encoding="utf-8") as f:
        f.write("\n".join(md))
    json_path = os.path.join(BASE, "ad_report.json")
    with open(json_path, "w", encoding="utf-8") as f:
        json.dump(all_ads_data, f, ensure_ascii=False, indent=2)

    print("处理文件:", txts)
    print("截断字:", CUTOFF_FROM, f"({len(CUTOFF_SET)}字)")
    print("异体字母折叠:", "启用" if _HAS_UNI else "未安装unidecode")
    print(f"固定词组切割(v{SCANNER_VERSION}): 可信词组={phrase_cnt}条, "
          f"P2跨广告切割=开(泛化多字), P3完整词组跨边缘=开, "
          f"P4角组合切割=开, "
          f"C4b={{{''.join(sorted(GRAMMAR_RIGHT_CUT))}}}, 尾吸收=开, 旧已入CORE, "
          f"收缩后强字复核=开")
    print("Markdown 报告已生成:", report_path)
    print("JSON 统计已生成:", json_path)
    print(f"怀疑行: {t_susp} 广告片段: {t_ad}")
    timer_report(f"ad_scan v{SCANNER_VERSION}")


# ==================================================================
# v6.1.8+: 外部API — 供AdCleaner GUI调用, 检测单行文本
# ==================================================================
_API_READY = False


def api_init(txt_files=None):
    """初始化词组表(等价main()的Pass A)。幂等, 可重复调用。
    txt_files: 语料txt路径列表; None=扫描BASE目录下所有txt。"""
    global _API_READY
    if _API_READY:
        return True
    if txt_files is None:
        txt_files = sorted(glob.glob(os.path.join(BASE, "*.txt")))
    low_data = []
    for p in txt_files:
        try:
            with open(p, "r", encoding="utf-8", errors="ignore") as f:
                lns = [ln.rstrip("\r\n") for ln in f]
        except OSError:
            continue
        for ln in lns:
            sc, _, regions = line_score(ln)
            if sc < SUSPECT_THRESHOLD:
                mask = bytearray(len(ln))
                for rs, re_ in regions:
                    for q in range(max(0, rs - 1), min(len(ln), re_ + 1)):
                        mask[q] = 1
                codes = bytes(
                    2 if (ch in CORE or ch in SUPP)
                    else (1 if is_normal_cjk(ch) else 0)
                    for ch in ln)
                low_data.append((ln, codes, mask))
    _, coh = build_edge_bigrams(low_data)
    build_phrases(coh)
    _API_READY = True
    return True


def api_detect(line):
    """检测单行 → dict(总得分/得分构成/正则命中/字符贡献/广告span及阶段演变)。
    text=原始文本, disp=可视化文本, spans[i].steps=增量步骤列表,
    rejects=被拒片段及原因(供GUI解释"为什么怀疑行却无片段")。
    v6.2.0: 计分明细直接来自score_line_detail(), 与main流程同源同口径。"""
    api_init()
    score, region_idx, regions, detail = score_line_detail(line)
    traces = []
    rejects = []
    spans, logs = find_ad_spans(line, region_idx, regions,
                                traces=traces, rejects=rejects)
    kept = []
    for i, (s, e) in enumerate(spans):
        if not _should_exclude(line[s:e]):
            kept.append({"span": [s, e], "text": line[s:e],
                         "disp": _disp_match_text(line[s:e]),
                         "trace": logs[i] if i < len(logs) else "",
                         "steps": traces[i] if i < len(traces) else []})

    return {
        "version": SCANNER_VERSION,
        "score": score,
        "threshold": SUSPECT_THRESHOLD,
        "suspect": score >= SUSPECT_THRESHOLD,
        # v6.2.0: 明细与main流程同源(score_line_detail), 不再重复实现
        "regex_hits": detail["regex_hits"],
        "char_hits": detail["char_hits"],
        "regex_pts": detail["regex_pts"],
        "char_pts": detail["char_pts"],
        "plain_pts": detail["plain_pts"],
        "punct_pts": detail["punct_pts"],
        "phrase_cnt": len(PHRASES),
        "spans": kept,
        "rejects": rejects,  # v6.1.9c: 被拒片段及原因
    }


if __name__ == "__main__":
    main()
