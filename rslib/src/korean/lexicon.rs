// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

//! Words whose pronunciation does not follow from their spelling.
//!
//! Each word is respelled so that applying the regular rules to the new
//! spelling gives the right result, including before particles: 꽃잎 is listed
//! as 꽃닢, which turns 꽃잎 into [꼰닙] and 꽃잎이 into [꼰니피].
//!
//! The lists concentrate on words that learners meet early. A word that is
//! missing here is not necessarily regular; [super::pronunciation] reports the
//! patterns that are known to be unreliable.

use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Entry {
    Respelled(&'static str),
    /// Two words share this spelling, and only one of them is pronounced
    /// according to the respelling.
    Homograph(&'static str),
    Regular,
}

/// The longest listed word that `word` starts with.
pub(super) fn longest_prefix(word: &str) -> Option<(&str, Entry)> {
    word.char_indices()
        .map(|(start, c)| &word[..start + c.len_utf8()])
        .rev()
        .find_map(|prefix| ENTRIES.get(prefix).map(|&entry| (prefix, entry)))
}

static ENTRIES: LazyLock<HashMap<&'static str, Entry>> = LazyLock::new(|| {
    let mut entries = HashMap::new();
    for (list, entry) in [
        (SINO_KOREAN_TENSING, Entry::Respelled as fn(_) -> _),
        (COMPOUND_TENSING, Entry::Respelled),
        (INSERTED_N, Entry::Respelled),
        (OTHER_CHANGES, Entry::Respelled),
        (HOMOGRAPHS, Entry::Homograph),
    ] {
        entries.extend(list.split_whitespace().map(|pair| {
            let (word, respelling) = pair.split_once('=').expect("word=respelling");
            (word, entry(respelling))
        }));
    }
    entries.extend(
        REGULAR
            .split_whitespace()
            .map(|word| (word, Entry::Regular)),
    );
    entries
});

/// Article 26: ㄷ, ㅅ and ㅈ become tense after ㄹ in many words of Chinese
/// origin.
const SINO_KOREAN_TENSING: &str = "
    갈등=갈뜽 갈색=갈쌕 갈증=갈쯩
    결단=결딴 결산=결싼 결석=결썩 결속=결쏙 결손=결쏜 결승=결씅 결실=결씰 결심=결씸
    결재=결째 결점=결쩜 결정=결쩡 결제=결쩨 결정적=결쩡적
    골동품=골똥품 달성=달썽 돌진=돌찐 말살=말쌀 멸시=멸씨 멸종=멸쫑
    몰두=몰뚜 몰상식=몰쌍식 몰지각=몰찌각
    물자=물짜 물정=물쩡 물증=물쯩 물질=물찔 밀도=밀또 밀수=밀쑤 밀접=밀쩝 밀집=밀찝
    발달=발딸 발동=발똥 발사=발싸 발산=발싼 발상=발쌍 발생=발쌩 발성=발썽 발송=발쏭
    발신=발씬 발작=발짝 발전=발쩐
    별도=별또 별세=별쎄 별장=별짱 불시=불씨 불신=불씬 불순=불쑨 불성실=불썽실
    설득=설뜩 설사=설싸 설정=설쩡 솔직=솔찍
    실속=실쏙 실수=실쑤 실습=실씁 실시=실씨 실신=실씬 실장=실짱 실재=실째 실적=실쩍
    실정=실쩡 실제=실쩨 실존=실쫀 실종=실쫑 실직=실찍 실질=실찔 사실상=사실쌍
    열등=열뜽 열성=열썽 열세=열쎄 열심=열씸 열정=열쩡 열중=열쭝 열대=열때
    울산=울싼 월세=월쎄 월수입=월쑤입
    일단=일딴 일당=일땅 일대=일때 일동=일똥 일등=일뜽 일상=일쌍 일생=일쌩 일석=일썩
    일시=일씨 일식=일씩 일정=일쩡 일제=일쩨 일종=일쫑 일주=일쭈 일주일=일쭈일 일자=일짜
    절단=절딴 절대=절때 절도=절또 절실=절씰 절정=절쩡 절제=절쩨 졸도=졸또
    질서=질써 질소=질쏘 질주=질쭈 질적=질쩍 질색=질쌕
    철도=철또 철사=철싸 철수=철쑤 철자=철짜 철저=철쩌 철제=철쩨
    출산=출싼 출생=출쌩 출석=출썩 출세=출쎄 출신=출씬 출장=출짱 출전=출쩐 출제=출쩨
    칠십=칠씹 탈선=탈썬 탈세=탈쎄 탈수=탈쑤 탈진=탈찐 특별시=특별씨
    팔십=팔씹 팔자=팔짜 파출소=파출쏘 경찰서=경찰써
    필사=필싸 필수=필쑤 필승=필씅 필자=필짜 필적=필쩍
    활동=활똥 활성=활썽 활자=활짜 활주로=활쭈로 홀수=홀쑤
    열둘=열뚤 열두=열뚜 열셋=열쎗 열다섯=열따섯
    갈대=갈때 걸작=걸짝 결선=결썬 결성=결썽 골대=골때 뇌졸중=뇌졸쭝 동질성=동질썽 말단=말딴
    발단=발딴 불상=불쌍 설상=설쌍 실상=실쌍 아열대=아열때 알선=알썬 예술성=예술썽 율동=율똥
    자율성=자율썽 저출산=저출싼 절전=절쩐 졸지=졸찌 철새=철쌔 출동=출똥 출시=출씨
    무질서=무질써 공공질서=공공질써 교통질서=교통질써 광물질=광물찔 이물질=이물찔 말실수=말실쑤
    준결승=준결씅 연갈색=연갈쌕 진갈색=진갈쌕 칠전팔기=칠쩐팔기 해열제=해열쩨 현실성=현실썽 위계질서=위계질써 구사일생=구사일쌩
";

/// Article 28 and similar cases: the second part of a compound starts with a
/// tense consonant that is not written.
const COMPOUND_TENSING: &str = "
    문법=문뻡 헌법=헌뻡 사법=사뻡 민법=민뻡 형법=형뻡 기법=기뻡 용법=용뻡 어법=어뻡
    높임법=높임뻡
    화법=화뻡 편법=편뻡 수법=수뻡 비법=비뻡 준법=준뻡 맞춤법=맞춤뻡 사용법=사용뻡
    요리법=요리뻡 치료법=치료뻡 조리법=조리뻡 표기법=표기뻡 발음법=발음뻡
    여권=여꿘 인권=인꿘 정권=정꿘 증권=증꿘 채권=채꿘 주권=주꿘 태권도=태꿘도 유권자=유꿘자
    입장권=입장꿘 항공권=항공꿘 승차권=승차꿘 주차권=주차꿘 탑승권=탑승꿘 상품권=상품꿘
    수도권=수도꿘 시민권=시민꿘 투표권=투표꿘 선거권=선거꿘 상위권=상위꿘 하위권=하위꿘
    할인권=할인꿘 회원권=회원꿘 생활권=생활꿘 경제권=경제꿘 왕권=왕꿘 공권력=공꿘녁
    눈병=눈뼝 물병=물뼝 술병=술뼝 전염병=전염뼝 심장병=심장뼝 당뇨병=당뇨뼝 피부병=피부뼝
    정신병=정신뼝 성인병=성인뼝 유전병=유전뼝 백혈병=백혈뼝 난치병=난치뼝 불치병=불치뼝 위장병=위장뼝 화병=화뼝
    학생증=학생쯩 신분증=신분쯩 면허증=면허쯩 사원증=사원쯩 회원증=회원쯩 주민등록증=주민등록쯩
    염증=염쯩 통증=통쯩 싫증=실쯩 궁금증=궁금쯩 건망증=건망쯩 우울증=우울쯩 불면증=불면쯩
    합병증=합병쯩 후유증=후유쯩 현기증=현기쯩 불안증=불안쯩
    장점=장쩜 단점=단쩜 장단점=장단쩜 관점=관쩜 초점=초쩜 요점=요쩜 쟁점=쟁쩜 중점=중쩜
    시점=시쩜 이점=이쩜 허점=허쩜 만점=만쩜 평점=평쩜 감점=감쩜 문제점=문제쩜 공통점=공통쩜
    차이점=차이쩜 개선점=개선쩜 전환점=전환쩜 반환점=반환쩜 정점=정쩜 기점=기쩜 점수=점쑤
    가능성=가능썽 필요성=필요썽 중요성=중요썽 인간성=인간썽 위험성=위험썽 다양성=다양썽
    정체성=정체썽 창의성=창의썽 안전성=안전썽 생산성=생산썽 신뢰성=신뢰썽 효율성=효율썽
    전문성=전문썽 사회성=사회썽 공정성=공정썽 관련성=관련썽
    감수성=감수썽 경제성=경제썽 대중성=대중썽 독창성=독창썽 순수성=순수썽 실용성=실용썽
    알칼리성=알칼리썽 우수성=우수썽 유연성=유연썽 유창성=유창썽 융통성=융통썽 일관성=일관썽
    장래성=장래썽 존엄성=존엄썽 참을성=참을썽 타당성=타당썽 특수성=특수썽
    성격=성껵 인격=인껵 품격=품껵 본격=본껵 엄격=엄껵
    조건=조껀 사건=사껀 안건=안껀 용건=용껀 요건=요껀 여건=여껀 문건=문껀 인건비=인껀비
    무조건=무조껀
    치과=치꽈 내과=내꽈 외과=외꽈 안과=안꽈 소아과=소아꽈 피부과=피부꽈 산부인과=산부인꽈
    정형외과=정형외꽈 성형외과=성형외꽈 이비인후과=이비인후꽈 신경과=신경꽈
    비뇨기과=비뇨기꽈 정신과=정신꽈 문과=문꽈 이과=이꽈 의과=의꽈 성과=성꽈
    눈길=눈낄 손길=손낄 발길=발낄 산길=산낄 밤길=밤낄 물길=물낄 불길=불낄 지름길=지름낄
    갈림길=갈림낄 출근길=출근낄 퇴근길=퇴근낄 빙판길=빙판낄 살길=살낄
    눈빛=눈삧 달빛=달삧 불빛=불삧 별빛=별삧 은빛=은삧 달밤=달빰 여름밤=여름빰 겨울밤=겨울빰
    한밤중=한밤쭝 겨울잠=겨울짬
    비빔밥=비빔빱 아침밥=아침빱 점심밥=점심빱 술집=술찝 빵집=빵찝 안방=안빵
    용돈=용똔 거스름돈=거스름똔 장난감=장난깜 신랑감=신랑깜 신붓감=신붓깜
    물가=물까 주가=주까 원가=원까 단가=단까 정가=정까 유가=유까 할인가=할인까 평가=평까
    강가=강까 길가=길까 눈가=눈까
    길거리=길꺼리 볼거리=볼꺼리 일거리=일꺼리 먹을거리=먹을꺼리 걱정거리=걱정꺼리
    고민거리=고민꺼리 이야깃거리=이야깃꺼리
    글자=글짜 문자=문짜 한자=한짜 점자=점짜 개수=개쑤 건수=건쑤 치수=치쑤 조회수=조회쑤
    인기=인끼 광기=광끼 영장=영짱 안내장=안내짱 초대장=초대짱 추천장=추천짱
    물고기=물꼬기 손가락=손까락 발가락=발까락 손바닥=손빠닥 발바닥=발빠닥 땅바닥=땅빠닥
    방바닥=방빠닥 길바닥=길빠닥 손등=손뜽 발등=발뜽 등불=등뿔 눈동자=눈똥자 눈사람=눈싸람
    눈살=눈쌀 눈금=눈끔 손금=손끔 손재주=손째주 발걸음=발껄음 발자국=발짜국 발자취=발짜취
    물속=물쏙 산속=산쏙 땅속=땅쏙 꿈속=꿈쏙 마음속=마음쏙 가슴속=가슴쏙
    물소리=물쏘리 발소리=발쏘리 숨소리=숨쏘리 종소리=종쏘리 말소리=말쏘리 판소리=판쏘리
    웃음소리=웃음쏘리 울음소리=울음쏘리 봄바람=봄빠람 강바람=강빠람 신바람=신빠람
    보잘것없=보잘껃없 시적=시쩍 영적=영쩍 몸집=몸찝 몸짓=몸찟 말재주=말째주
    물방울=물빵울 솔방울=솔빵울 물줄기=물쭐기 술잔=술짠 술자리=술짜리 일자리=일짜리
    별자리=별짜리 일손=일쏜 말솜씨=말쏨씨 잠버릇=잠뻐릇 말버릇=말뻐릇 문고리=문꼬리
    산골=산꼴 산더미=산떠미 하늘색=하늘쌕 쓸데=쓸떼 갈수록=갈쑤록 줄넘기=줄넘끼
    관용구=관용꾸 글귀=글뀌 열쇠=열쐬 보름달=보름딸 달동네=달똥네
    고가품=고까품 전과자=전꽈자 문구멍=문꾸멍 발길질=발낄질 설사병=설싸뼝 결승점=결씅쩜
    결정권=결쩡꿘 눈가루=눈까루 대문자=대문짜 소문자=소문짜 과대평가=과대평까 과소평가=과소평까 재평가=재평까
    우물가=우물까 엄지손가락=엄지손까락 새끼손가락=새끼손까락 집게손가락=집게손까락
    운전면허증=운전면허쯩 영주권=영주꿘 신경외과=신경외꽈 민물고기=민물꼬기 바닷물고기=바닷물꼬기
    검은빛=검은삧 붉은빛=붉은삧
    물개=물깨 심줄=심쭐 꿈결=꿈껼 잠결=잠껼 숨결=숨껼 눈곱=눈꼽 술기운=술끼운 숨구멍=숨꾸멍
    산봉우리=산뽕우리 온돌방=온돌빵 밤바다=밤빠다 밤바람=밤빠람 밤공기=밤꽁기 밤잠=밤짬
    겨울비=겨울삐 사기죄=사기쬐 웃음거리=웃음꺼리 사냥감=사냥깜 장독대=장똑대 장조=장쪼 면발=면빨
    연령대=연령때 만둣국=만둣꾹
";

/// Article 29: ㄴ appears before ㅣ or a y-glide at the boundary inside a
/// compound.
const INSERTED_N: &str = "
    꽃잎=꽃닢 깻잎=깻닢 나뭇잎=나뭇닢 솔잎=솔닢 찻잎=찻닢 풀잎=풀닢 단풍잎=단풍닢
    담요=담뇨 솜이불=솜니불 홑이불=홑니불 눈요기=눈뇨기
    색연필=색년필 한여름=한녀름 올여름=올녀름 늦여름=늦녀름 신여성=신녀성 양옆=양녚
    알약=알냑 물약=물냑 두통약=두통냑 소독약=소독냑 구급약=구급냑 내복약=내복냑
    서울역=서울녁 부산역=부산녁 강남역=강남녁 시청역=시청녁 환승역=환승녁 전철역=전철녁
    지하철역=지하철녁
    신혼여행=신혼녀행 배낭여행=배낭녀행 수학여행=수학녀행
    휘발유=휘발뉴 식용유=식용뉴 관절염=관절념 생활용품=생활뇽품 백분율=백분뉼 출산율=출싼뉼
    삼림욕=삼림뇩 일광욕=일광뇩 반신욕=반신뇩 물엿=물녓 태양열=태양녈 교육열=교육녈 종착역=종착녁
    연말연시=연말년시
    볼일=볼닐 별일=별닐 웬일=웬닐 집안일=집안닐 잡일=잡닐 앞일=앞닐 막일=막닐 밤일=밤닐
    낮일=낮닐 옛일=옛닐 뒷일=뒷닐 허드렛일=허드렛닐
    낯익=낯닉 불이익=불니익 옛날이야기=옛날니야기 옛이야기=옛니야기 짓이기=짓니기
    정육면=정뉵면 총영사=총녕사 열여섯=열녀섯 열여덟=열녀덟 열일곱=열닐곱
";

/// Compounds that treat the first part as if it stood alone (article 15), and
/// words that do not fit elsewhere.
const OTHER_CHANGES: &str = "
    첫인상=첟인상 겉옷=걷옷 웃옷=욷옷 웃어른=욷어른 헛웃음=헏웃음 값어치=갑어치 낱알=낟알
    굶주=굼주 넓적=넙적 넓죽=넙죽 넓둥글=넙둥글
    신다=신따 껴안다=껴안따 끌어안다=끌어안따
    뜻있=뜯있 만유인력=만유일력 입원료=입원뇨 출연료=출연뇨 온라인=온나인 원룸=원눔 다운로드=다운노드
";

/// For example, 잠자리 is [잠자리] for a dragonfly and [잠짜리] for a bed.
const HOMOGRAPHS: &str = "
    안다=안따 잠자리=잠짜리 대가=대까 고가=고까 시가=시까 문구=문꾸 상장=상짱
    지적=지쩍 사적=사쩍 인적=인쩍 공적=공쩍 전과=전꽈 분수=분쑤 강점=강쩜
";

/// Words that match an unreliable pattern, or that start like one of the words
/// above, but are pronounced as expected. Words like 불법 and 효과, which may
/// be said either way, are also listed here.
const REGULAR: &str = "
    방법 불법 위법 제법 기권 질병 물건 보건 수건 손수건 가격 간격 감격 공격 사격 원격 자격 체격 추격
    충격 타격 파격 견과 결과 경과 교과 부과 불과 사과 일과 제과 초과 통과 한과 효과 역효과
    점점 지점 서점 상점 매점 대리점 면세점 문구점 백화점 식품점 전문점 제과점 편의점 할인점
    영수증 큰길 간밤 군밤 인공위성 대기만성 웅성웅성 대가족 유가족 영장류 개수대
    잘생기 잘살 잘지내 별다르 물들 길들 일삼 줄짓 줄다리기 줄줄이 슬슬 빌딩 기말시험 말다툼 발돋움
    한자리 눈가리 눈가림 대가리 분수령 분수대 분수없 시가지 시가전 시가행진 고가구 강점기 개수작
    횡설수설 부작용 불필요 재활용 동시통역 공공연 근검절약 금지옥엽 천생연분 회갑연 피부과학
";

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn respellings_keep_the_number_of_syllables() {
        for (word, entry) in ENTRIES.iter() {
            if let Entry::Respelled(respelling) | Entry::Homograph(respelling) = entry {
                assert_eq!(
                    word.chars().count(),
                    respelling.chars().count(),
                    "{word}={respelling}"
                );
                assert_ne!(word, respelling);
            }
        }
    }

    #[test]
    fn words_are_listed_only_once() {
        let listed: usize = [
            SINO_KOREAN_TENSING,
            COMPOUND_TENSING,
            INSERTED_N,
            OTHER_CHANGES,
            HOMOGRAPHS,
            REGULAR,
        ]
        .iter()
        .map(|list| list.split_whitespace().count())
        .sum();
        assert_eq!(ENTRIES.len(), listed);
    }

    #[test]
    fn longest_prefix_prefers_the_more_specific_word() {
        assert_eq!(longest_prefix("대가족이"), Some(("대가족", Entry::Regular)));
        assert_eq!(
            longest_prefix("대가"),
            Some(("대가", Entry::Homograph("대까")))
        );
        assert_eq!(longest_prefix("대나무"), None);
    }
}
