//! Colours for code. One reader goes through a line and knows from the line before where it is: in a comment, in a text over several lines, in a script inside of a page.
//! A language is one entry in `LANGS`.
use std::{collections::HashMap, path::Path, sync::LazyLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Ink { Plain, Comment, Str, Escape, Number, Word, Type, Const, Call, Sign, Attr, Tag, Prop, Head, Link, Added, Removed }
use Ink::*;

/// A text in the code: how it begins and ends, whether `\` protects the next character, whether it goes over several lines, and how code inside of it begins.
#[derive(Clone, Copy)]
struct Quote { open: &'static str, close: &'static str, escape: bool, long: bool, hole: &'static str }
const fn q(open: &'static str, close: &'static str) -> Quote { Quote { open, close, escape: true, long: false, hole: "" } }
const fn raw(open: &'static str, close: &'static str) -> Quote { Quote { escape: false, ..q(open, close) } }
const fn long(open: &'static str, close: &'static str) -> Quote { Quote { long: true, ..q(open, close) } }
const fn wide(open: &'static str, close: &'static str) -> Quote { Quote { escape: false, ..long(open, close) } }
const fn hole(q: Quote, hole: &'static str) -> Quote { Quote { hole, ..q } }

#[derive(Clone, Copy, PartialEq)]
enum How { Plain, Code, Page, Style, Mark, Keys, Yaml, Diff }

/// What else is special, one bit each.
const CASE: u32 = 1; // words in capitals or not, as in SQL
const CAPS: u32 = 2; // a name with a capital is a type
const RUST: u32 = 4; // lifetimes, r#""#, macros, #[...]
const AT: u32 = 8; // @decorators
const PRE: u32 = 16; // #include
const DOLLAR: u32 = 32; // $names
const DASH: u32 = 64; // names-with-dashes and -options
const REGEX: u32 = 128; // /.../ in places where a value can stand
const TAGS: u32 = 256; // <Tags> in the code
const NEST: u32 = 512; // comments in comments
const KEYS: u32 = 1024; // "name": is a name
const HASH: u32 = 2048; // # only begins a comment after a space
const LUA: u32 = 4096; // [[...]], [==[...]==]
const PERCENT: u32 = 8192; // %name%
const CPP: u32 = 16384; // R"x(...)x"
const COLON: u32 = 32768; // a line that ends with : begins a block

pub struct Lang { pub name: &'static str, /** Endings, and whole names of files. */ pub ends: &'static str, how: How, /** What begins a comment to the end of the line. */ line: &'static [&'static str], block: Option<(&'static str, &'static str)>, quotes: &'static [Quote], words: &'static str, types: &'static str, consts: &'static str, flags: u32 }
const NONE: Lang = Lang { name: "Plain text", ends: "txt log text", how: How::Plain, line: &[], block: None, quotes: &[], words: "", types: "", consts: "", flags: 0 };
const C: Lang = Lang { how: How::Code, line: &["//"], block: Some(("/*", "*/")), quotes: &[q("\"", "\""), q("'", "'")], consts: "true false null NULL nullptr", ..NONE };
const HASHES: Lang = Lang { how: How::Code, line: &["#"], quotes: &[q("\"", "\""), q("'", "'")], consts: "true false null nil", ..NONE };
const JS: Lang = Lang {
    quotes: &[q("\"", "\""), q("'", "'"), hole(long("`", "`"), "${")], consts: "true false null undefined NaN Infinity this super",
    words: "async await break case catch class const continue debugger default delete do else export extends finally for from function get if import in instanceof let new of return set static switch throw try typeof var void while with yield",
    types: "Array Boolean Date Error Function JSON Map Math Number Object Promise Proxy RegExp Set String Symbol WeakMap WeakSet BigInt console document window globalThis process", flags: CAPS | AT | REGEX | TAGS, ..C
};
const TS: &str = "abstract any as asserts async await boolean break case catch class const continue debugger declare default delete do else enum export extends finally for from function get if implements import in infer instanceof interface is keyof let module namespace never new number object of override private protected public readonly return satisfies set static string switch symbol throw try type typeof unique unknown var void while with yield";
const SH_QUOTES: &[Quote] = &[hole(long("\"", "\""), "$"), wide("'", "'"), hole(long("`", "`"), "$")];
const PAGE: Lang = Lang { how: How::Page, block: Some(("<!--", "-->")), quotes: &[wide("\"", "\""), wide("'", "'")], ..NONE };
const INI: Lang = Lang { how: How::Keys, line: &["#", ";"], quotes: &[wide("\"\"\"", "\"\"\""), wide("'''", "'''"), q("\"", "\""), raw("'", "'")], consts: "true false yes no on off null none", flags: CASE | HASH, ..NONE };

pub static LANGS: &[Lang] = &[
    NONE,
    Lang { name: "Batch", ends: "bat cmd", line: &["::", "rem "], block: None, quotes: &[raw("\"", "\"")], words: "if else for in do goto call exit set setlocal endlocal echo pause shift not exist defined errorlevel start title cls cd chdir md mkdir rd rmdir del erase copy xcopy robocopy move ren rename type find findstr pushd popd equ neq lss leq gtr geq color path prompt choice timeout tasklist taskkill reg sc net where", consts: "on off nul con", flags: CASE | PERCENT, ..C },
    Lang { name: "C", ends: "c h", words: "auto break case const continue default do else enum extern for goto if inline register restrict return sizeof static struct switch typedef union volatile while _Alignas _Alignof _Atomic _Generic _Noreturn _Static_assert _Thread_local constexpr typeof", types: "bool char double float int long short signed unsigned void size_t ssize_t ptrdiff_t wchar_t int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t intptr_t uintptr_t FILE BOOL DWORD HANDLE HWND LRESULT WPARAM LPARAM", flags: PRE, ..C },
    Lang { name: "C++", ends: "cpp cc cxx hpp hh hxx ino ixx cppm inl", words: "alignas alignof and asm auto break case catch class co_await co_return co_yield concept const const_cast consteval constexpr constinit continue decltype default delete do dynamic_cast else enum explicit export extern final for friend goto if import inline module mutable namespace new noexcept not operator or override private protected public register reinterpret_cast requires return sizeof static static_assert static_cast struct switch template thread_local throw try typedef typeid typename union using virtual volatile while xor", types: "bool char char8_t char16_t char32_t double float int long short signed unsigned void size_t wchar_t string string_view vector map set unordered_map unordered_set unique_ptr shared_ptr optional variant pair tuple int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t", consts: "true false nullptr NULL this", flags: PRE | CPP, ..C },
    Lang { name: "C#", ends: "cs csx", quotes: &[long("\"\"\"", "\"\"\""), hole(wide("$@\"", "\""), "{"), hole(q("$\"", "\""), "{"), wide("@\"", "\""), q("\"", "\""), q("'", "'")], words: "abstract add alias as ascending async await base break case catch checked class const continue default delegate descending do else enum event explicit extern finally fixed for foreach from get global goto group if implicit in init interface internal into is join let lock nameof namespace new not on operator or orderby out override params partial private protected public readonly record ref remove required return sealed select set sizeof stackalloc static struct switch throw try typeof unchecked unsafe using value var virtual volatile when where while with yield", types: "bool byte char decimal double dynamic float int long nint nuint object sbyte short string uint ulong ushort void", consts: "true false null this", flags: CAPS | PRE, ..C },
    Lang { name: "CMake", ends: "cmake CMakeLists.txt", block: Some(("#[[", "]]")), quotes: &[hole(long("\"", "\""), "$")], words: "if elseif else endif foreach endforeach while endwhile function endfunction macro endmacro return include set unset option project add_executable add_library target_link_libraries target_include_directories find_package message cmake_minimum_required", consts: "ON OFF TRUE FALSE PUBLIC PRIVATE INTERFACE REQUIRED", flags: CASE | DOLLAR, ..HASHES },
    Lang { name: "CSS", ends: "css scss sass less styl", how: How::Style, words: "important", flags: DASH, ..C },
    Lang { name: "Dart", ends: "dart", quotes: &[hole(long("'''", "'''"), "${"), hole(long("\"\"\"", "\"\"\""), "${"), raw("r'", "'"), raw("r\"", "\""), hole(q("'", "'"), "${"), hole(q("\"", "\""), "${")], words: "abstract as assert async await base break case catch class const continue covariant default deferred do dynamic else enum export extends extension external factory final finally for get if implements import in interface is late library mixin new on operator part required rethrow return sealed set show static super switch sync throw try typedef var void when while with yield", types: "bool double int num", consts: "true false null this", flags: CAPS | AT, ..C },
    Lang { name: "Diff", ends: "diff patch rej", how: How::Diff, ..NONE },
    Lang { name: "Dockerfile", ends: "dockerfile Dockerfile Containerfile", quotes: SH_QUOTES, words: "FROM AS RUN CMD LABEL MAINTAINER EXPOSE ENV ADD COPY ENTRYPOINT VOLUME USER WORKDIR ARG ONBUILD STOPSIGNAL HEALTHCHECK SHELL", flags: DOLLAR | HASH, ..HASHES },
    Lang { name: "Elixir", ends: "ex exs", quotes: &[hole(long("\"\"\"", "\"\"\""), "#{"), hole(q("\"", "\""), "#{"), q("'", "'")], words: "after alias and case catch cond def defexception defimpl defmacro defmodule defp defprotocol defstruct do else end fn for if import in not or quote raise receive require rescue try unless unquote use when with", consts: "true false nil", flags: CAPS | AT, ..HASHES },
    Lang { name: "Go", ends: "go", quotes: &[q("\"", "\""), wide("`", "`"), q("'", "'")], words: "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var", types: "any bool byte comparable complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr", consts: "true false nil iota", ..C },
    Lang { name: "GraphQL", ends: "graphql gql", quotes: &[wide("\"\"\"", "\"\"\""), q("\"", "\"")], words: "query mutation subscription fragment on type interface union enum input scalar schema extend directive implements repeatable", types: "Int Float String Boolean ID", flags: CAPS | AT | DOLLAR, ..HASHES },
    Lang { name: "Haskell", ends: "hs lhs", line: &["--"], block: Some(("{-", "-}")), quotes: &[q("\"", "\"")], words: "as case class data default deriving do else family forall foreign hiding if import in infix infixl infixr instance let module newtype of qualified then type where", consts: "True False", flags: CAPS | NEST, ..C },
    Lang { name: "HTML", ends: "html htm xhtml vue svelte astro razor cshtml hbs ejs", ..PAGE },
    Lang { name: "INI", ends: "ini cfg conf config inf properties env editorconfig gitconfig reg desktop service url rc npmrc .env .editorconfig .gitconfig .npmrc", ..INI },
    Lang { name: "Java", ends: "java", quotes: &[long("\"\"\"", "\"\"\""), q("\"", "\""), q("'", "'")], words: "abstract assert break case catch class const continue default do else enum extends final finally for goto if implements import instanceof interface native new non-sealed package permits private protected public record return sealed static strictfp super switch synchronized throw throws transient try var volatile while yield", types: "boolean byte char double float int long short void", consts: "true false null this", flags: CAPS | AT, ..C },
    Lang { name: "JavaScript", ends: "js mjs cjs jsx", ..JS },
    Lang { name: "JSON", ends: "json jsonc json5 webmanifest map geojson code-workspace har ipynb", quotes: &[q("\"", "\""), q("'", "'")], consts: "true false null NaN Infinity", flags: KEYS, ..C },
    Lang { name: "Kotlin", ends: "kt kts gradle groovy", quotes: &[hole(wide("\"\"\"", "\"\"\""), "${"), hole(q("\"", "\""), "${"), q("'", "'")], words: "abstract actual annotation as break by catch class companion const constructor continue crossinline data def do else enum expect external final finally for fun get if import in infix init inline inner interface internal is lateinit noinline object open operator out override package private protected public reified return sealed set suspend tailrec throw try typealias val var vararg when where while", consts: "true false null this super it", flags: CAPS | AT, ..C },
    Lang { name: "Lua", ends: "lua luau", line: &["--"], block: None, words: "and break do else elseif end for function goto if in local not or repeat return then until while continue", types: "string table math io os coroutine debug package utf8", consts: "true false nil self", flags: LUA, ..C },
    Lang { name: "Makefile", ends: "mk mak Makefile makefile GNUmakefile", quotes: &[raw("\"", "\""), raw("'", "'")], words: "ifeq ifneq ifdef ifndef else endif include define endef export override unexport vpath", flags: DOLLAR, ..HASHES },
    Lang { name: "Markdown", ends: "md markdown mdx mdown rmd", how: How::Mark, ..NONE },
    Lang { name: "Nix", ends: "nix", block: Some(("/*", "*/")), quotes: &[hole(wide("''", "''"), "${"), hole(long("\"", "\""), "${")], words: "assert else if in inherit let or rec then with import", ..HASHES },
    Lang { name: "Objective-C", ends: "m mm", quotes: &[q("@\"", "\""), q("\"", "\""), q("'", "'")], words: "break case const continue default do else enum extern for goto if in nonatomic assign return self sizeof static strong struct super switch typedef union volatile weak while copy readonly", types: "BOOL char double float id instancetype int long NSInteger NSUInteger short unsigned void SEL", consts: "YES NO nil NULL true false", flags: CAPS | AT | PRE, ..C },
    Lang { name: "Pascal", ends: "pas dpr lpr pp", block: Some(("{", "}")), quotes: &[raw("'", "'")], words: "and array as begin case class const constructor destructor div do downto else end except finally for function goto if implementation in inherited interface is mod not object of on or packed private procedure program property protected public published raise record repeat set shl shr then to try type unit until uses var virtual while with xor", types: "boolean byte cardinal char double integer int64 longint pointer real string word", consts: "true false nil self result", flags: CASE, ..C },
    Lang { name: "Perl", ends: "pl pm t", quotes: &[hole(long("\"", "\""), "$"), long("'", "'")], words: "and cmp continue do else elsif eq for foreach ge given goto gt if last le local lt my ne next no not or our package print redo require return say sub unless until use when while x xor die", flags: DOLLAR | HASH, ..HASHES },
    Lang { name: "PHP", ends: "php phtml php3", how: How::Page, line: &["//", "#"], block: Some(("/*", "*/")), quotes: &[hole(long("\"", "\""), "$"), long("'", "'")], words: "abstract and array as break callable case catch class clone const continue declare default do echo else elseif empty enddeclare endfor endforeach endif endswitch endwhile enum exit extends final finally fn for foreach function global goto if implements include include_once instanceof insteadof interface isset list match namespace new or print private protected public readonly require require_once return static switch throw trait try unset use var while xor yield", types: "bool float int iterable mixed never object string void", consts: "true false null TRUE FALSE NULL self parent", flags: CAPS | DOLLAR },
    Lang { name: "PowerShell", ends: "ps1 psm1 psd1", block: Some(("<#", "#>")), quotes: &[hole(wide("@\"", "\"@"), "$"), wide("@'", "'@"), hole(wide("\"", "\""), "$"), wide("'", "'")], words: "begin break catch class continue data do dynamicparam else elseif end enum exit filter finally for foreach from function hidden if in param process return static switch throw trap try until using while", types: "string int long bool switch array hashtable object void datetime psobject pscustomobject", flags: CASE | DOLLAR | DASH, consts: "", ..HASHES },
    Lang { name: "Protobuf", ends: "proto", words: "syntax package import option message enum service rpc returns stream repeated optional required oneof map reserved extend extensions to public weak edition", types: "double float int32 int64 uint32 uint64 sint32 sint64 fixed32 fixed64 sfixed32 sfixed64 bool string bytes", flags: CAPS, ..C },
    Lang { name: "Python", ends: "py pyw pyi pyx SConstruct", quotes: &[hole(long("f\"\"\"", "\"\"\""), "{"), hole(long("f'''", "'''"), "{"), long("r\"\"\"", "\"\"\""), long("r'''", "'''"), long("b\"\"\"", "\"\"\""), hole(q("f\"", "\""), "{"), hole(q("f'", "'"), "{"), hole(q("rf\"", "\""), "{"), hole(q("fr\"", "\""), "{"), q("r\"", "\""), q("r'", "'"), q("b\"", "\""), q("b'", "'"), q("rb\"", "\""), q("rb'", "'"), q("br\"", "\""), long("\"\"\"", "\"\"\""), long("'''", "'''"), q("\"", "\""), q("'", "'")], words: "and as assert async await break case class continue def del elif else except finally for from global if import in is lambda match nonlocal not or pass raise return try type while with yield", types: "bool bytes bytearray complex dict float frozenset int list object set str tuple Exception", consts: "True False None self cls NotImplemented Ellipsis __name__ __file__ __main__", flags: CAPS | AT | COLON, ..HASHES },
    Lang { name: "R", ends: "r R Rprofile", words: "break else for function if in next repeat return while library require", consts: "TRUE FALSE NULL NA NaN Inf", ..HASHES },
    Lang { name: "Ruby", ends: "rb rake gemspec ru podspec Gemfile Rakefile Podfile Vagrantfile Brewfile", quotes: &[hole(long("\"", "\""), "#{"), long("'", "'"), hole(long("`", "`"), "#{")], words: "alias and begin break case class def defined? do else elsif end ensure extend for if in include lambda loop module next not or prepend private proc protected public raise redo require require_relative rescue retry return super then undef unless until when while yield attr_accessor attr_reader attr_writer", consts: "true false nil self", flags: CAPS | AT | DOLLAR, ..HASHES },
    Lang { name: "Rust", ends: "rs ron", quotes: &[q("b\"", "\""), q("c\"", "\""), long("\"", "\"")], words: "as async await break const continue crate dyn else enum extern fn for gen if impl in let loop macro_rules match mod move mut pub raw ref return static struct super trait type union unsafe use where while yield", types: "bool char f16 f32 f64 f128 i8 i16 i32 i64 i128 isize str u8 u16 u32 u64 u128 usize", consts: "true false self Self None Some Ok Err", flags: CAPS | RUST | NEST, ..C },
    Lang { name: "Scala", ends: "scala sc sbt", quotes: &[hole(wide("\"\"\"", "\"\"\""), "${"), hole(q("\"", "\""), "${"), q("'", "'")], words: "abstract case catch class def do else enum export extends extension final finally for given if implicit import inline lazy match new object opaque open override package private protected return sealed then throw trait transparent try type using val var while with yield", consts: "true false null this super", flags: CAPS | AT | NEST, ..C },
    Lang { name: "Shell", ends: "sh bash zsh ksh fish command bashrc zshrc profile .bashrc .zshrc .profile .bash_profile PKGBUILD", quotes: SH_QUOTES, words: "alias break case continue do done echo elif else esac eval exec exit export fi for function if in local read readonly return select set shift source then trap unset until while cd printf test", flags: DOLLAR | HASH | DASH, ..HASHES },
    Lang { name: "SQL", ends: "sql ddl dml psql", line: &["--"], quotes: &[wide("'", "'"), raw("\"", "\""), raw("`", "`")], words: "add all alter and any as asc authorization backup begin between by cascade case check column commit constraint create cross current database default delete desc distinct drop else end escape except exec execute exists explain fetch for foreign from full function grant group having if ilike in index inner insert intersect into is join key left like limit merge natural not of offset on or order outer over partition primary procedure recursive references replace returning revoke right rollback row rows schema select sequence set table temporary then to top transaction trigger truncate union unique update use using values view when where window with", types: "bigint binary bit blob boolean bytea char date datetime decimal double float int integer interval json jsonb money nchar numeric nvarchar real serial smallint text time timestamp timestamptz tinyint uuid varbinary varchar", consts: "true false null", flags: CASE, ..C },
    Lang { name: "Swift", ends: "swift", quotes: &[hole(long("\"\"\"", "\"\"\""), "\\("), hole(q("\"", "\""), "\\(")], words: "actor any as associatedtype async await break case catch class continue convenience default defer deinit do dynamic else enum extension fallthrough fileprivate final for func get guard if import in indirect infix init inout internal is isolated lazy let mutating nonisolated nonmutating open operator optional override postfix precedencegroup prefix private protocol public repeat required rethrows return sending set some static struct subscript super switch throw throws try typealias unowned var weak where while willSet didSet", consts: "true false nil self Self", flags: CAPS | AT | PRE | NEST, ..C },
    Lang { name: "TOML", ends: "toml Cargo.lock", line: &["#"], ..INI },
    Lang { name: "TypeScript", ends: "ts mts cts", words: TS, flags: CAPS | AT | REGEX, ..JS },
    Lang { name: "TypeScript (TSX)", ends: "tsx", words: TS, ..JS },
    Lang { name: "Visual Basic", ends: "vb vbs bas vba", line: &["'", "rem "], block: None, quotes: &[raw("\"", "\"")], words: "addhandler and andalso as byref byval call case catch class const continue declare dim do each else elseif end enum erase error event exit finally for friend function get global goto handles if implements imports in inherits interface is let lib like loop me mod module mustinherit namespace new next not nothing of on option optional or orelse overrides preserve private property protected public raiseevent readonly redim resume return select set shared static step stop structure sub then throw to try until using wend when while with withevents xor", types: "boolean byte char date decimal double integer long object short single string variant", consts: "true false nothing null empty", flags: CASE, ..C },
    Lang { name: "XML", ends: "xml xaml svg xsd xsl xslt csproj vcxproj vbproj fsproj props targets resx plist rss atom manifest nuspec slnx wxs gpx kml storyboard xib", ..PAGE },
    Lang { name: "YAML", ends: "yml yaml clang-format clang-tidy", how: How::Yaml, quotes: &[q("\"", "\""), raw("'", "'")], consts: "true false yes no on off null True False", flags: HASH, ..HASHES },
    Lang { name: "Zig", ends: "zig zon", block: None, quotes: &[q("\"", "\""), q("'", "'")], words: "align allowzero and anyframe asm async await break callconv catch comptime const continue defer else enum errdefer error export extern fn for if inline linksection noalias nosuspend opaque or orelse packed pub resume return struct suspend switch test threadlocal try union unreachable usingnamespace var volatile while", types: "anyerror anyopaque anytype bool f16 f32 f64 f128 i8 i16 i32 i64 i128 isize noreturn type u8 u16 u32 u64 u128 usize void", consts: "true false null undefined", flags: CAPS | AT, ..C },
];

static WORDS: LazyLock<Vec<HashMap<&'static str, Ink>>> = LazyLock::new(|| LANGS.iter().map(|l| [(l.types, Type), (l.consts, Const), (l.words, Word)].into_iter().flat_map(|(s, i)| s.split_ascii_whitespace().map(move |w| (w, i))).collect()).collect());
pub fn by_name(name: &str) -> Option<usize> { LANGS.iter().position(|l| l.name == name) }
/// By the name of the file. `None`: not known.
pub fn by_file(p: &Path) -> Option<usize> {
    let name = p.file_name()?.to_string_lossy().to_string();
    // Whole names first: CMakeLists.txt is no text
    let find = |s: &str| LANGS.iter().position(|l| l.ends.split_ascii_whitespace().any(|e| e == s));
    find(&name).or_else(|| find(&p.extension()?.to_string_lossy().to_lowercase()))
}
/// By what stands at the beginning, for a file whose name says nothing.
pub fn by_start(s: &str) -> Option<usize> {
    let s = s.trim_start_matches('\u{FEFF}').trim_start();
    let low: String = s.chars().take(120).collect::<String>().to_lowercase();
    let name = if let Some(l) = low.strip_prefix("#!") {
        let l = l.lines().next().unwrap_or_default();
        [("python", "Python"), ("node", "JavaScript"), ("deno", "TypeScript"), ("ruby", "Ruby"), ("perl", "Perl"), ("php", "PHP"), ("pwsh", "PowerShell"), ("lua", "Lua"), ("sh", "Shell")].iter().find(|x| l.contains(x.0))?.1
    } else if low.starts_with("<?php") { "PHP" } else if low.starts_with("<?xml") { "XML" } else if low.starts_with("<!doctype html") || low.starts_with("<html") { "HTML" } else if low.starts_with("diff --git") { "Diff" } else { return None };
    by_name(name)
}
impl Lang {
    /// Text to read, not code: long lines are wrapped, and brackets are left alone.
    pub fn prose(&self) -> bool { matches!(self.how, How::Plain | How::Mark) }
    /// What a line begins with that is no code any more, for the key that turns lines off.
    pub fn off(&self) -> Option<(&'static str, &'static str)> { match (self.how, self.line.first()) { (How::Mark, _) => Some(("<!--", "-->")), (How::Page, _) if self.name != "PHP" => self.block, (How::Style, _) => self.block, (_, Some(l)) => Some((if *l == "rem " { "rem" } else { l }, "")), _ => self.block } }
    pub fn colon(&self) -> bool { self.flags & COLON != 0 }
}

/// Where the reader is at the beginning of a line: what is open, the last one opened at the end. Deeper than eight nobody writes.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct State { open: [(u8, u8); 8], n: u8 }
const COMMENT: u8 = 1; // how deep
const TEXT: u8 = 2; // which quote
const RAW: u8 = 3; // how many # or =
const HOLE: u8 = 4; // brackets open inside
const TAG: u8 = 5; // 0 begins something, 1 ends it, 2 is a script, 3 a style
const INSIDE: u8 = 6; // between tags in code, how deep
const SCRIPT: u8 = 7; // which language
const FENCE: u8 = 8; // code in Markdown, language + 1
const BRACE: u8 = 9; // { } of a style, how deep
impl State {
    fn top(&self) -> (u8, u8) { if self.n == 0 { (0, 0) } else { self.open[self.n as usize - 1] } }
    fn push(&mut self, m: u8, k: u8) { if (self.n as usize) < self.open.len() { self.open[self.n as usize] = (m, k); self.n += 1; } }
    fn pop(&mut self) { if self.n > 0 { self.n -= 1; self.open[self.n as usize] = (0, 0); } }
    fn set(&mut self, k: u8) { if self.n > 0 { self.open[self.n as usize - 1].1 = k; } }
    fn find(&self, m: u8) -> Option<(usize, u8)> { (0..self.n as usize).find(|i| self.open[*i].0 == m).map(|i| (i, self.open[i].1)) }
    fn down_to(&mut self, n: usize) { while self.n as usize > n { self.pop(); } }
}

/// The colours of one line: where each ends, and what it is. `st` goes on with the next line.
pub fn line(lang: usize, st: &mut State, s: &str) -> Vec<(u32, Ink)> {
    let mut r = Reader { s, b: s.as_bytes(), i: 0, out: vec![], st: *st, last: 0, value: true, makes: false };
    let l = &LANGS[lang];
    match l.how {
        How::Plain => {}
        How::Code => r.code(lang, s.len()),
        How::Page => r.page(lang),
        How::Style => r.style(lang, s.len()),
        How::Mark => r.mark(),
        How::Keys => r.keys(lang, "=:"),
        How::Yaml => r.yaml(lang),
        How::Diff => { let k = match r.b.first() { _ if s.starts_with("+++") || s.starts_with("---") || s.starts_with("diff ") || s.starts_with("index ") => Head, Some(b'+') => Added, Some(b'-') => Removed, Some(b'@') => Attr, _ => Plain }; r.put(s.len(), k); }
    }
    *st = r.st;
    r.out
}

struct Reader<'a> { s: &'a str, b: &'a [u8], i: usize, out: Vec<(u32, Ink)>, st: State, /** The last character that was no space. */ last: u8, /** A value can stand here, so / begins a pattern and < a tag. */ value: bool, /** The next name is that of a function. */ makes: bool }
fn begins(c: char) -> bool { c.is_alphabetic() || c == '_' }

impl Reader<'_> {
    /// Up to `to` it is `ink`.
    fn put(&mut self, to: usize, ink: Ink) {
        let mut to = to.min(self.s.len());
        while !self.s.is_char_boundary(to) { to += 1; }
        if to <= self.i { return; }
        if let Some(l) = self.out.last_mut() && l.1 == ink { l.0 = to as u32; } else { self.out.push((to as u32, ink)); }
        self.i = to;
    }
    fn rest(&self) -> &str { &self.s[self.i..] }
    fn at(&self, k: usize) -> u8 { self.b.get(self.i + k).copied().unwrap_or(0) }
    /// End of the name that begins at `i`.
    fn name(&self, i: usize, dash: bool) -> usize { self.s[i..].char_indices().find(|(n, c)| !(c.is_alphanumeric() || *c == '_' || dash && *c == '-' && self.s[i + n + 1..].starts_with(|c: char| c.is_alphanumeric() || c == '-'))).map_or(self.s.len(), |x| i + x.0) }
    fn number(&mut self) {
        let hex = self.at(0) == b'0' && matches!(self.at(1) | 32, b'x' | b'b' | b'o');
        let mut k = self.i;
        while k < self.b.len() {
            let c = self.b[k];
            let sign = matches!(c, b'+' | b'-') && !hex && matches!(self.b[k - 1] | 32, b'e') && k > self.i;
            let dot = c == b'.' && !hex && self.b.get(k + 1).is_none_or(|n| *n != b'.' && !(n.is_ascii_alphabetic() && *n | 32 != b'e' && *n | 32 != b'f'));
            if c.is_ascii_alphanumeric() || c == b'_' || c == b'\'' && self.b.get(k + 1).is_some_and(|n| n.is_ascii_digit()) && k > self.i || dot || sign { k += 1; } else { break; }
        }
        self.put(k.max(self.i + 1), Number);
        (self.last, self.value) = (b'0', false);
    }

    /// Code of `lang` up to `end`.
    fn code(&mut self, lang: usize, end: usize) {
        let l = &LANGS[lang];
        let has = |f: u32| l.flags & f != 0;
        let first = self.s.len() - self.s.trim_start().len();
        while self.i < end {
            match self.st.top() {
                (COMMENT, deep) => { self.comment(l.block.unwrap_or(("/*", "*/")), deep, has(NEST), end); continue; }
                (TEXT, k) => { self.text(l.quotes.get(k as usize).copied().unwrap_or(q("\"", "\"")), end); continue; }
                (RAW, n) => { self.raw(n, l.flags, end); continue; }
                (TAG, k) => { self.tag(k, end); continue; }
                (INSIDE, _) => { self.inside(end); continue; }
                _ => {}
            }
            let (i, c) = (self.i, self.at(0));
            if c.is_ascii_whitespace() { let k = self.b[i..end].iter().position(|c| !c.is_ascii_whitespace()).map_or(end, |n| i + n); self.put(k, Plain); continue; }
            // Lua: --[[ ... ]] and [[ ... ]]
            if has(LUA) && (c == b'[' || self.rest().starts_with("--[")) {
                let from = if c == b'[' { 0 } else { 2 };
                let level = self.b[i + from + 1..].iter().take_while(|c| **c == b'=').count();
                if self.at(from + 1 + level) == b'[' { self.put(i + from + 2 + level, if from == 0 { Str } else { Comment }); self.st.push(RAW, level as u8 * 2 + (from > 0) as u8); continue; }
            }
            if let Some((o, _)) = l.block && self.rest().starts_with(o) && !(c == b'#' && has(PRE)) { self.put(i + o.len(), Comment); self.st.push(COMMENT, 1); continue; }
            if l.line.iter().any(|m| if m.as_bytes()[0].is_ascii_alphabetic() { i == first && self.rest().get(..m.len()).is_some_and(|r| r.eq_ignore_ascii_case(m)) || i == first && self.rest().trim_end().eq_ignore_ascii_case(m.trim_end()) } else { self.rest().starts_with(m) && !(*m == "::" && i != first) }) && !(has(HASH) && i > 0 && !self.b[i - 1].is_ascii_whitespace()) { self.put(end, Comment); continue; }
            if has(PRE) && c == b'#' && i == first {
                let k = self.name(i + 1 + self.s[i + 1..].bytes().take_while(|c| *c == b' ').count(), false);
                let inc = self.s[i..k].ends_with("include") || self.s[i..k].ends_with("import");
                self.put(k, Attr);
                if inc && self.rest().trim_start().starts_with('<') { self.put(end, Str); }
                continue;
            }
            if has(RUST) {
                if self.rest().starts_with("#[") || self.rest().starts_with("#![") {
                    let mut deep = 0;
                    let k = self.b[i..end].iter().position(|c| { if *c == b'[' { deep += 1; } else if *c == b']' { deep -= 1; } *c == b']' && deep == 0 }).map_or(end, |n| i + n + 1);
                    self.put(k, Attr);
                    continue;
                }
                let p = if self.rest().starts_with("br") || self.rest().starts_with("cr") { 2 } else { 1 };
                if matches!(c, b'r' | b'b' | b'c') && self.at(p - 1) == b'r' {
                    let n = self.b[i + p..].iter().take_while(|c| **c == b'#').count();
                    if self.at(p + n) == b'"' { self.put(i + p + n + 1, Str); self.st.push(RAW, n as u8); continue; }
                }
                if c == b'\'' {
                    let mut x = self.s[i + 1..].chars();
                    let (a, b) = (x.next(), x.next());
                    if a == Some('\\') { let k = self.s[i + 2..].char_indices().skip(1).find(|x| x.1 == '\'').map_or(i + 2, |x| i + 3 + x.0); self.put(k, Str); } else if b == Some('\'') { self.put(i + 2 + a.map_or(0, char::len_utf8), Str); } else { let k = self.name(i + 1, false); self.put(k.max(i + 1), Attr); }
                    (self.last, self.value) = (b'"', false);
                    continue;
                }
            }
            if has(CPP) && self.rest().starts_with("R\"") && let Some(n) = self.s[i + 2..].find('(').filter(|n| *n < 17) { self.put(i + 3 + n, Str); self.st.push(RAW, n as u8); continue; }
            // The name of a value in JSON
            if has(KEYS) && matches!(c, b'"' | b'\'') && let Some(e) = self.shut(i, end) && self.s[e..end].trim_start().starts_with(':') { self.put(e, Prop); (self.last, self.value) = (b'"', false); continue; }
            if let Some(k) = l.quotes.iter().position(|q| self.rest().starts_with(q.open)) {
                self.put(i + l.quotes[k].open.len(), Str);
                self.st.push(TEXT, k as u8);
                continue;
            }
            if c.is_ascii_digit() || c == b'.' && self.last != b'.' && self.at(1).is_ascii_digit() { self.number(); continue; }
            if has(PERCENT) && c == b'%' {
                let k = match self.s[i + 1..].find('%') { Some(n) if n > 0 && self.s[i + 1..i + 1 + n].bytes().all(|c| c.is_ascii_alphanumeric() || b"_:~-,.=()".contains(&c)) => i + n + 2, _ => i + 2 };
                self.put(k, Prop); self.last = b'a'; continue;
            }
            if has(DOLLAR) && c == b'$' { self.dollar(); (self.last, self.value) = (b'a', false); continue; }
            if has(AT) && c == b'@' { let k = self.name(i + 1, false); self.put(k.max(i + 1), Attr); self.last = b'@'; continue; }
            if has(DASH) && c == b'-' && self.at(1).is_ascii_alphabetic() && (i == 0 || self.b[i - 1].is_ascii_whitespace()) { let k = self.name(i + 1, true); self.put(k, Attr); self.last = b'a'; continue; }
            let ch = self.rest().chars().next().unwrap_or(' ');
            if begins(ch) { self.word(lang, end); continue; }
            if has(TAGS) && c == b'<' && self.value && (self.at(1).is_ascii_alphabetic() || matches!(self.at(1), b'>')) && !self.generic() { self.st.push(INSIDE, 0); self.open_tag(); continue; }
            if has(REGEX) && c == b'/' && self.value && let Some(k) = self.pattern() { self.put(k, Escape); (self.last, self.value) = (b'/', false); continue; }
            if let (HOLE, n) = self.st.top() {
                let close = if self.st.n > 1 && let (TEXT, k) = self.st.open[self.st.n as usize - 2] && l.quotes.get(k as usize).is_some_and(|q| q.hole.ends_with('(')) { (b'(', b')') } else { (b'{', b'}') };
                if c == close.0 { self.st.set(n.saturating_add(1)); }
                if c == close.1 { if n <= 1 { self.st.pop(); self.put(i + 1, Escape); (self.last, self.value) = (c, false); continue; } self.st.set(n - 1); }
            }
            self.put(i + ch.len_utf8(), if c < 128 { Sign } else { Plain });
            (self.last, self.value) = (c, !matches!(c, b')' | b']' | b'}'));
        }
        // What cannot go on in the next line ends here
        while let (TEXT, k) = self.st.top() && !l.quotes.get(k as usize).is_some_and(|q| q.long) && !(self.b.last() == Some(&b'\\') && !has(CASE)) { self.st.pop(); if self.st.top().0 == HOLE { self.st.pop(); } }
    }
    /// Where the text that begins at `i` ends, if it does so in this line.
    fn shut(&self, i: usize, end: usize) -> Option<usize> { let mut k = i + 1; while k < end { if self.b[k] == b'\\' { k += 1; } else if self.b[k] == self.b[i] { return Some(k + 1); } k += 1; } None }
    fn word(&mut self, lang: usize, end: usize) {
        let l = &LANGS[lang];
        let has = |f: u32| l.flags & f != 0;
        let i = self.i;
        let mut k = self.name(i, has(DASH)).min(end);
        if has(RUST) && self.s[i..].starts_with("r#") { k = self.name(i + 2, false); }
        if self.b.get(k) == Some(&b'?') && l.words.contains("defined?") && &self.s[i..k] == "defined" { k += 1; }
        let w = &self.s[i..k];
        let known = if has(CASE) { WORDS[lang].get(w.to_ascii_lowercase().as_str()).or_else(|| WORDS[lang].get(w.to_ascii_uppercase().as_str())) } else { WORDS[lang].get(w) }.copied();
        let after = self.s[k..].trim_start();
        // A name after a point is never a keyword: x.type, x.match
        let part = self.last == b'.' && !self.s[..i].ends_with("..");
        let ink = match known {
            Some(x) if !part && !(has(REGEX) && after.starts_with(':') && self.last != b'?' && !matches!(w, "default" | "case")) => x,
            _ if has(RUST) && after.starts_with('!') && !after.starts_with("!=") => { k += self.s[k..].len() - after.len() + 1; Call }
            _ if after.starts_with('(') || self.makes => Call,
            _ if has(DASH) && w.contains('-') && has(CASE) => Call,
            _ if has(CAPS) && w.starts_with(char::is_uppercase) => if w.len() > 1 && !w.contains(char::is_lowercase) { Const } else { Type },
            _ if has(REGEX) && after.starts_with(':') && self.last != b'?' || part => Prop,
            _ => Plain,
        };
        self.put(k, ink);
        // After `return` a value follows, after a name an operator
        self.makes = ink == Word && matches!(w, "fn" | "func" | "fun" | "function" | "def" | "sub");
        (self.last, self.value) = (b'a', ink == Word && !matches!(w, "this" | "super"));
    }
    /// $name, ${name}, $(command), $1.
    fn dollar(&mut self) {
        let i = self.i;
        let k = match self.at(1) { b'{' => self.s[i..].find('}').map_or(self.s.len(), |n| i + n + 1), b'(' => i + 2, c if c.is_ascii_digit() || b"?!#@*$-".contains(&c) && !(c == b'$' && self.at(2).is_ascii_alphabetic()) => i + 2, _ => { let mut k = self.name(i + 1, false); while self.b.get(k) == Some(&b':') && self.b.get(k + 1).is_some_and(|c| c.is_ascii_alphabetic()) { k = self.name(k + 1, false); } k } };
        self.put(k.max(i + 1), Prop);
    }
    fn comment(&mut self, (o, c): (&str, &str), mut deep: u8, nest: bool, end: usize) {
        let mut k = self.i;
        while k < end {
            let r = &self.b[k..end];
            if r.starts_with(c.as_bytes()) { k += c.len(); deep -= 1; if deep == 0 { self.st.pop(); return self.put(k, Comment); } }
            else if nest && r.starts_with(o.as_bytes()) { k += o.len(); deep = deep.saturating_add(1); } else { k += 1; }
        }
        self.st.set(deep);
        self.put(end, Comment);
    }
    /// In a text, up to its end or to code inside of it.
    fn text(&mut self, q: Quote, end: usize) {
        while self.i < end {
            let r = &self.b[self.i..end];
            if q.escape && r[0] == b'\\' && !(!q.hole.is_empty() && r.starts_with(q.hole.as_bytes())) {
                // \n, \x1b, \u{1F600}
                let long = match r.get(1) { Some(b'x') => 4, Some(b'u') if r.get(2) == Some(&b'{') => r.iter().position(|c| *c == b'}').map_or(2, |n| n + 1), Some(b'u') => 6, _ => 2 };
                let long = if r.get(2..long).is_some_and(|x| x.iter().all(|c| c.is_ascii_hexdigit() || matches!(c, b'{' | b'}'))) { long } else { 2 };
                self.put((self.i + long).min(end), Escape);
                continue;
            }
            // "" inside of a text that knows no \ is one quote
            if r.starts_with(q.close.as_bytes()) {
                if !q.escape && q.close.len() == 1 && r.get(1) == Some(&q.close.as_bytes()[0]) { let k = self.i + 2; self.put(k, Escape); continue; }
                self.put(self.i + q.close.len(), Str);
                self.st.pop();
                (self.last, self.value) = (b'"', false);
                return;
            }
            if q.hole == "$" && r[0] == b'$' { self.dollar(); continue; }
            if !q.hole.is_empty() && q.hole != "$" && r.starts_with(q.hole.as_bytes()) {
                if q.hole == "{" && r.get(1) == Some(&b'{') { self.put(self.i + 2, Escape); continue; }
                self.put(self.i + q.hole.len(), Escape);
                self.st.push(HOLE, 1);
                self.value = true;
                return;
            }
            let k = r[1..].iter().position(|c| *c == b'\\' && q.escape || *c == q.close.as_bytes()[0] || !q.hole.is_empty() && *c == q.hole.as_bytes()[0]).map_or(end, |n| self.i + 1 + n);
            self.put(k, Str);
        }
    }
    /// r#"..."#, R"x(...)x", [==[...]==]: nothing inside of it means anything.
    fn raw(&mut self, n: u8, flags: u32, end: usize) {
        let (lua, cpp) = (flags & LUA != 0, flags & CPP != 0);
        let (level, ink) = if lua { (n as usize / 2, if n % 2 == 1 { Comment } else { Str }) } else { (n as usize, Str) };
        let closes = |r: &[u8]| -> Option<usize> {
            if lua { return (r[0] == b']' && r[1..].iter().take(level).filter(|c| **c == b'=').count() == level && r.get(level + 1) == Some(&b']')).then_some(level + 2); }
            if cpp { return (r[0] == b')' && r.get(level + 1) == Some(&b'"') && !r[1..=level].contains(&b')')).then_some(level + 2); }
            (r[0] == b'"' && r[1..].iter().take(level).filter(|c| **c == b'#').count() == level).then_some(level + 1)
        };
        for k in self.i..end { if let Some(more) = closes(&self.b[k..end]) { self.st.pop(); self.put(k + more, ink); (self.last, self.value) = (b'"', false); return; } }
        self.put(end, ink);
    }
    /// A pattern between two strokes. `None`: it is a division after all.
    fn pattern(&self) -> Option<usize> {
        let (mut k, mut set) = (self.i + 1, false);
        if matches!(self.at(1), b' ' | b'=' | b'*' | b'/') { return None; }
        while let Some(c) = self.b.get(k) {
            match c { b'\\' => k += 1, b'[' => set = true, b']' => set = false, b'/' if !set => return Some(k + 1 + self.b[k + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).count()), _ => {} }
            k += 1;
        }
        None
    }

    // ---- tags
    /// <T,>(x) and <T extends Y>(x) are no tags.
    fn generic(&self) -> bool { let r = self.s[self.name(self.i + 1, false)..].trim_start(); r.starts_with(',') || r.starts_with("extends ") }
    /// < or </ with its name.
    fn open_tag(&mut self) {
        let (i, ends) = (self.i, self.at(1) == b'/');
        self.put(i + 1 + ends as usize, Sign);
        let k = self.s[self.i..].char_indices().find(|(_, c)| !(c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.' | '!' | '?'))).map_or(self.s.len(), |x| self.i + x.0);
        let name = self.s[self.i..k].to_ascii_lowercase();
        self.put(k, Tag);
        self.st.push(TAG, if ends { 1 } else if name == "script" { 2 } else if name == "style" { 3 } else { 0 });
    }
    /// Inside of < >: names, texts, and in code also { }.
    fn tag(&mut self, kind: u8, end: usize) {
        while self.i < end {
            let (i, c) = (self.i, self.at(0));
            match c {
                b'>' | b'/' if c == b'>' || self.at(1) == b'>' => {
                    self.put(i + if c == b'>' { 1 } else { 2 }, Sign);
                    self.st.pop();
                    if let (INSIDE, n) = self.st.top() {
                        let n = if c == b'/' { n } else if kind == 1 { n.saturating_sub(1) } else { n.saturating_add(1) };
                        if n == 0 { self.st.pop(); } else { self.st.set(n); }
                        (self.last, self.value) = (b')', false);
                    } else if c == b'>' && kind >= 2 { let ts = self.s[..i].contains("ts") && self.s[..i].contains("lang"); self.st.push(SCRIPT, by_name(if kind == 3 { "CSS" } else if ts { "TypeScript" } else { "JavaScript" }).unwrap_or(0) as u8); }
                    return;
                }
                b'"' | b'\'' => { let k = self.b[i + 1..end].iter().position(|x| *x == c).map_or(end, |n| i + n + 2); self.put(k, Str); }
                b'{' if self.st.find(INSIDE).is_some() => { self.put(i + 1, Escape); self.st.push(HOLE, 1); self.value = true; return; }
                b' ' | b'\t' => self.put(i + 1, Plain),
                _ => { let k = self.b[i..end].iter().position(|c| matches!(c, b' ' | b'\t' | b'=' | b'>' | b'/' | b'"' | b'\'' | b'{')).map_or(end, |n| i + n); if k == i { self.put(i + 1, Sign); } else { let val = self.s[..i].ends_with('='); self.put(k, if val { Str } else { Prop }); } }
            }
        }
    }
    /// Words between tags in code, up to the next < or {.
    fn inside(&mut self, end: usize) {
        while self.i < end {
            let i = self.i;
            match self.at(0) {
                b'<' => return self.open_tag(),
                b'{' => { self.put(i + 1, Escape); self.st.push(HOLE, 1); self.value = true; return; }
                _ => { let k = self.b[i..end].iter().position(|c| matches!(c, b'<' | b'{')).map_or(end, |n| i + n); self.put(k, Plain); }
            }
        }
    }
    /// HTML, XML and PHP.
    fn page(&mut self, lang: usize) {
        let all = self.s.len();
        let php = LANGS[lang].name == "PHP";
        while self.i < all {
            // A script or style goes on until its end tag, whatever is open in it
            if let Some((n, inner)) = self.st.find(SCRIPT) {
                let low = self.s[self.i..].to_ascii_lowercase();
                let own = inner as usize == lang;
                let stop = if own { low.find("?>") } else if LANGS[inner as usize].name == "CSS" { low.find("</style") } else { low.find("</script") };
                let end = stop.map_or(all, |k| self.i + k);
                if LANGS[inner as usize].how == How::Style { self.style(inner as usize, end) } else { self.code(inner as usize, end) }
                if stop.is_some() { self.st.down_to(n); if own { self.put(end + 2, Attr); } }
                continue;
            }
            match self.st.top() { (COMMENT, d) => { self.comment(("<!--", "-->"), d, false, all); continue; } (TAG, k) => { self.tag(k, all); continue; } _ => {} }
            let r = self.rest();
            if r.starts_with("<!--") { self.put(self.i + 4, Comment); self.st.push(COMMENT, 1); }
            else if php && r.starts_with("<?") { let k = if r.starts_with("<?php") { 5 } else if r.starts_with("<?=") { 3 } else { 2 }; self.put(self.i + k, Attr); self.st.push(SCRIPT, lang as u8); self.value = true; }
            else if r.starts_with("<![CDATA[") { let k = r.find("]]>").map_or(all, |n| self.i + n + 3); self.put(k, Str); }
            else if r.starts_with('<') && r[1..].starts_with(|c: char| c.is_alphabetic() || matches!(c, '/' | '!' | '?')) { self.open_tag(); }
            else if r.starts_with('&') && let Some(n) = r.find(';').filter(|n| *n < 12) { self.put(self.i + n + 1, Escape); }
            else { let k = r.char_indices().skip(1).find(|x| matches!(x.1, '<' | '&')).map_or(all, |x| self.i + x.0); self.put(k, Plain); }
        }
    }

    // ---- other files
    fn style(&mut self, lang: usize, end: usize) {
        while self.i < end {
            match self.st.top() { (COMMENT, d) => { self.comment(("/*", "*/"), d, false, end); continue; } (TEXT, k) => { self.text(if k == 0 { q("\"", "\"") } else { q("'", "'") }, end); if self.i >= end { self.st.pop(); } continue; } _ => {} }
            let (i, c) = (self.i, self.at(0));
            let deep = if let (BRACE, n) = self.st.top() { n } else { 0 };
            // `color: red` against `a:hover {`
            let head = |r: &str| { let e = r.find([';', '{', '}']); e.is_some_and(|e| r.as_bytes()[e] == b'{') || deep == 0 && e.is_none() };
            match c {
                b'/' if self.at(1) == b'*' => { self.put(i + 2, Comment); self.st.push(COMMENT, 1); }
                b'/' if self.at(1) == b'/' && !self.s[..i].ends_with(':') => self.put(end, Comment),
                b'"' | b'\'' => { self.put(i + 1, Str); self.st.push(TEXT, (c == b'\'') as u8); }
                b'{' => { self.put(i + 1, Sign); if deep == 0 { self.st.push(BRACE, 1); } else { self.st.set(deep.saturating_add(1)); } }
                b'}' => { self.put(i + 1, Sign); if deep == 1 { self.st.pop(); } else if deep > 1 { self.st.set(deep - 1); } }
                b'@' => { let k = self.name(i + 1, true); self.put(k.max(i + 1), Word); }
                b'!' => { let k = self.name(i + 1, false); self.put(k.max(i + 1), Word); }
                b'$' => { let k = self.name(i + 1, true); self.put(k.max(i + 1), Prop); }
                b'#' | b'.' if head(self.rest()) && !self.at(1).is_ascii_digit() => { let k = self.name(i + 1, true); self.put(k.max(i + 1), if c == b'#' { Attr } else { Type }); }
                b'#' => { let k = self.name(i + 1, false); self.put(k.max(i + 1), Number); }
                _ if c.is_ascii_digit() || matches!(c, b'.' | b'-') && self.at(1).is_ascii_digit() => { let k = self.b[i + 1..end].iter().position(|c| !(c.is_ascii_alphanumeric() || matches!(c, b'.' | b'%'))).map_or(end, |n| i + 1 + n); self.put(k, Number); }
                _ if c.is_ascii_alphabetic() || matches!(c, b'_' | b'-') || c >= 128 => {
                    let k = self.name(i + (c == b'-') as usize, true).max(i + self.rest().chars().next().map_or(1, char::len_utf8)).min(end);
                    let (w, after) = (&self.s[i..k], self.s[k..].trim_start());
                    let ink = if w.starts_with("--") { Prop } else if after.starts_with('(') { Call } else if head(self.rest()) { Tag } else if after.starts_with(':') && self.last != b':' { Prop } else { Plain };
                    self.put(k, ink);
                }
                _ => self.put(i + 1, if c.is_ascii_whitespace() { Plain } else { Sign }),
            }
            if !c.is_ascii_whitespace() { self.last = if c == b';' || c == b'{' { 0 } else if c == b':' { b':' } else { self.last }; }
        }
        let _ = lang;
    }
    /// `name = value`, and [parts].
    fn keys(&mut self, lang: usize, signs: &str) {
        let t = self.s.trim_start();
        let first = self.s.len() - t.len();
        if self.st.n == 0 && !t.is_empty() {
            self.put(first, Plain);
            if t.starts_with('[') && LANGS[lang].quotes.iter().all(|q| !t.starts_with(q.open)) && !t.contains('=') { let k = self.s.rfind(']').map_or(self.s.len(), |n| n + 1); self.put(k, Head); }
            else if !t.starts_with(['#', ';', '"', '\'']) && let Some(k) = t.find(|c| signs.contains(c)) { self.put(first + k, Prop); self.put(first + k + 1, Sign); }
            else if t.starts_with('"') && let Some(k) = t[1..].find('"').filter(|k| t[k + 2..].trim_start().starts_with('=')) { self.put(first + k + 2, Prop); }
        }
        self.code(lang, self.s.len());
    }
    fn yaml(&mut self, lang: usize) {
        let mut i = self.s.len() - self.s.trim_start().len();
        self.put(i, Plain);
        if self.s.starts_with("---") || self.s.starts_with("...") { return self.put(self.s.len(), Head); }
        while self.s[i..].starts_with("- ") { self.put(i + 1, Sign); i += 2 + self.s[i + 2..].len() - self.s[i + 2..].trim_start().len(); self.put(i, Plain); }
        // A name is what stands before ": " or before : at the end
        let r = &self.s[i..];
        if self.st.n == 0 && !r.starts_with('#') && let Some(k) = r.match_indices(':').map(|m| m.0).find(|k| r[k + 1..].is_empty() || r[k + 1..].starts_with(' ')).filter(|k| !r[..*k].contains(" #")) { self.put(i + k, Prop); self.put(i + k + 1, Sign); }
        // Only words that stand alone are values. The rest is text, with whatever is in it
        let v = self.rest().trim();
        let bare = v.split(" #").next().unwrap_or(v).trim();
        if self.st.n == 0 && !bare.is_empty() && !bare.starts_with(['"', '\'', '[', '{', '#', '&', '*', '!', '|', '>']) && !WORDS[lang].contains_key(bare) && bare.parse::<f64>().is_err() { let k = self.i + self.rest().find(bare).unwrap_or(0) + bare.len(); self.put(k, Str); }
        self.code(lang, self.s.len());
    }
    fn mark(&mut self) {
        let all = self.s.len();
        let t = self.s.trim_start();
        if let (Some((_, k)), fence) = (self.st.find(FENCE), t.starts_with("```") || t.starts_with("~~~")) {
            if fence && t.trim_end().trim_start_matches(['`', '~']).is_empty() { self.st.down_to(0); return self.put(all, Attr); }
            // The code in it is coloured like a file of its own
            let k = k as usize;
            return if k == 0 { self.put(all, Str) } else { match LANGS[k - 1].how { How::Style => self.style(k - 1, all), How::Keys => self.keys(k - 1, "=:"), How::Yaml => self.yaml(k - 1), How::Code => self.code(k - 1, all), How::Diff => { let mut st = State::default(); self.out = line(k - 1, &mut st, self.s); self.i = all; } _ => self.put(all, Str) } };
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            let name = t.trim_start_matches(['`', '~']).trim().split([' ', '{', ',']).next().unwrap_or_default().to_lowercase();
            let k = if name.is_empty() { None } else { LANGS.iter().position(|l| l.name.to_lowercase() == name || l.ends.split(' ').any(|e| e == name)) };
            self.st.push(FENCE, k.map_or(0, |k| k as u8 + 1));
            return self.put(all, Attr);
        }
        if t.starts_with('#') && t.trim_start_matches('#').starts_with([' ', '\t']) { return self.put(all, Head); }
        if t.starts_with('>') { return self.put(all, Comment); }
        if t.len() > 2 && t.trim_end().bytes().all(|c| matches!(c, b'-' | b'=' | b'*' | b'_')) { return self.put(all, Sign); }
        let first = all - t.len();
        self.put(first, Plain);
        let dot = t.bytes().take_while(u8::is_ascii_digit).count();
        if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") { self.put(first + 1, Word); } else if dot > 0 && t[dot..].starts_with(". ") { self.put(first + dot + 1, Word); }
        while self.i < all {
            let (i, r) = (self.i, self.rest());
            let pair = |m: &str| r.starts_with(m).then(|| r[m.len()..].find(m).filter(|n| *n > 0 && !r[m.len()..].starts_with(' ')).map(|n| i + n + 2 * m.len())).flatten();
            if r.starts_with('\\') { self.put(i + 2, Escape); }
            else if let Some(k) = pair("`") { self.put(k, Str); }
            else if let Some(k) = pair("**").or_else(|| pair("__")) { self.put(k, Type); }
            else if let Some(k) = pair("*").or_else(|| pair("~~")) { self.put(k, Const); }
            else if r.starts_with('[') && let Some(m) = r.find("](") && let Some(e) = r[m..].find(')') { self.put(i + m + 1, Call); self.put(i + m + e + 1, Link); }
            else if r.starts_with("http://") || r.starts_with("https://") { let k = r.find([' ', ')', '>', '"']).map_or(all, |n| i + n); self.put(k, Link); }
            else { let k = r.char_indices().skip(1).find(|(n, c)| matches!(c, '`' | '*' | '_' | '[' | '\\' | '~') || r[*n..].starts_with("http")).map_or(all, |x| i + x.0); self.put(k, Plain); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The parts of a text with what they are, spaces and plain words left out.
    fn read(lang: &str, s: &str) -> Vec<(String, Ink)> {
        let (lang, mut st, mut l) = (by_name(lang).unwrap(), State::default(), vec![]);
        for t in s.lines() {
            let c = line(lang, &mut st, t);
            let mut at = 0;
            for (to, k) in &c { assert!(*to as usize > at && t.is_char_boundary(*to as usize), "{t} {c:?}"); let w = t[at..*to as usize].trim(); if !w.is_empty() && *k != Plain { l.push((w.to_string(), *k)); } at = *to as usize; }
            assert!(at == t.len() || c.is_empty(), "{t}: {c:?}");
        }
        l
    }
    fn is(lang: &str, s: &str, want: &[(&str, Ink)]) { let l = read(lang, s); for (w, k) in want { assert!(l.iter().any(|x| x.0 == *w && x.1 == *k), "{lang}: {w} is not {k:?} in {l:?}"); } }

    #[test]
    fn rust() {
        is("Rust", "#[derive(Debug)]\npub fn go<'a>(x: &'a str) -> Vec<u8> { println!(\"{x}\\n\"); let c = 'c'; let r = r#\"a \" b\"#; 1..2; 0xFF_u8 } // end\n/* a /* b */ c */ let", &[("#[derive(Debug)]", Attr), ("pub", Word), ("go", Call), ("'a", Attr), ("Vec", Type), ("println!", Call), ("\\n", Escape), ("'c'", Str), ("r#\"a \" b\"#", Str), ("0xFF_u8", Number), ("// end", Comment), ("/* a /* b */ c */", Comment), ("let", Word), ("1", Number)]);
    }
    #[test]
    fn scripts() {
        is("JavaScript", "const s = `a ${b + `in ${1}` } c`; x = a / b / c; y = /[/\"]+/gi.test(z); o = { type: 1 }", &[("const", Word), ("`a", Str), ("${", Escape), ("1", Number), ("c`", Str), ("/[/\"]+/gi", Escape), ("test", Call), ("type", Prop)]);
        // Words between tags are words, and code after them is code again
        is("JavaScript", "return <div className=\"a\" on={() => go(1)}>don't return {name}<br/></div>;\nconst z = 1", &[("return", Word), ("div", Tag), ("className", Prop), ("\"a\"", Str), ("go", Call), ("br", Tag), ("const", Word)]);
        assert_eq!(read("JavaScript", "x = <a>const</a>").iter().filter(|x| x.1 == Word).count(), 0);
        is("TypeScript", "const f = <T>(x: Array<T>): x is string => x < 3;", &[("Array", Type), ("string", Word), ("3", Number)]);
        is("Python", "@app.route\ndef f(self):\n    \"\"\"long\n    text\"\"\"\n    return f\"{x!r} {{}} {len(y)}\" # end", &[("@app", Attr), ("def", Word), ("f", Call), ("self", Const), ("text\"\"\"", Str), ("return", Word), ("len", Call), ("{{", Escape), ("# end", Comment)]);
        is("PowerShell", "Get-ChildItem -Path \"$home\\x\" | % { $_.Name } <# a\nb #> if ($env:PATH -eq 1) {}", &[("Get-ChildItem", Call), ("-Path", Attr), ("$home", Prop), ("$_", Prop), ("b #>", Comment), ("if", Word), ("$env:PATH", Prop), ("-eq", Attr)]);
        is("Shell", "if [ \"$A\" = 1 ]; then echo ${B#x} a#b; fi # end", &[("if", Word), ("$A", Prop), ("${B#x}", Prop), ("fi", Word), ("# end", Comment)]);
        is("Batch", "@echo off\nREM words\nset X=%PATH%\n:: more", &[("echo", Word), ("REM words", Comment), ("%PATH%", Prop), (":: more", Comment)]);
        is("Lua", "--[==[ a\n]] b ]==] local s = [[x\ny]] -- end", &[("]] b ]==]", Comment), ("local", Word), ("y]]", Str), ("-- end", Comment)]);
        is("C++", "#include <vector>\nauto s = R\"x(a)\" b)x\"; int n = 1'000;", &[("#include", Attr), ("<vector>", Str), ("auto", Word), ("R\"x(a)\" b)x\"", Str), ("int", Type), ("1'000", Number)]);
        is("SQL", "SELECT count(*) FROM t WHERE a = 'it''s' -- x", &[("SELECT", Word), ("count", Call), ("''", Escape), ("-- x", Comment)]);
        is("Swift", "let s = \"a \\(b + 1) c\"", &[("\\(", Escape), ("1", Number), ("c\"", Str)]);
    }
    #[test]
    fn pages_and_data() {
        is("HTML", "<!-- a\nb --><p class=\"x\">if &amp; else</p><script>let a = '</p>';\nif (a) {}</script><style>\na:hover { color: #fff; }</style><b>", &[("b -->", Comment), ("p", Tag), ("class", Prop), ("&amp;", Escape), ("let", Word), ("'</p>'", Str), ("if", Word), ("color", Prop), ("#fff", Number), ("script", Tag), ("b", Tag)]);
        is("CSS", ".a > li:hover, #b {\n  margin: -1.5em auto; --x: rgb(1, 2, 3) !important;\n  &:focus { color: red }\n}\n@media (min-width: 3px) {}", &[(".a", Type), ("li", Tag), ("#b", Attr), ("margin", Prop), ("-1.5em", Number), ("--x", Prop), ("rgb", Call), ("!important", Word), ("color", Prop), ("@media", Word)]);
        is("JSON", "{ \"a\": \"b\", \"c\": [1.5e-3, true, null] }", &[("\"b\"", Str), ("1.5e-3", Number), ("true", Const)]);
        is("PHP", "<p><?php echo \"$a\"; // x ?></p>", &[("p", Tag), ("<?php", Attr), ("echo", Word), ("$a", Prop), ("?>", Attr)]);
        is("YAML", "# c\na: true\nb: http://x.y # z\n- c: \"d\"\n- plain text", &[("# c", Comment), ("a", Prop), ("true", Const), ("http://x.y", Str), ("# z", Comment), ("\"d\"", Str), ("plain text", Str)]);
        is("TOML", "[a.b]\nname = \"x\" # y\nl = [1, 2]\nt = \"\"\"a\nb\"\"\"\nz = false", &[("[a.b]", Head), ("name", Prop), ("\"x\"", Str), ("# y", Comment), ("1", Number), ("b\"\"\"", Str), ("z", Prop), ("false", Const)]);
        is("Markdown", "# Title\nSome **bold** `code` [a](b)\n```rust\nlet x = 1; /* a\n```\nplain\n> q", &[("# Title", Head), ("**bold**", Type), ("`code`", Str), ("(b)", Link), ("let", Word), ("/* a", Comment), ("> q", Comment)]);
        is("Diff", "--- a\n+new\n-old\n@@ 1", &[("--- a", Head), ("+new", Added), ("-old", Removed), ("@@ 1", Attr)]);
    }
    #[test]
    fn json_names() { is("JSON", "{ \"a\": \"b\" }", &[("\"a\"", Prop), ("\"b\"", Str)]); }
    #[test]
    fn knows_files() {
        let by = |s: &str| by_file(Path::new(s)).map(|n| LANGS[n].name);
        for (f, n) in [("a.RS", "Rust"), ("CMakeLists.txt", "CMake"), ("x.txt", "Plain text"), (".gitconfig", "INI"), ("Dockerfile", "Dockerfile"), ("a.b.tsx", "TypeScript (TSX)"), ("x.h", "C")] { assert_eq!(by(f), Some(n), "{f}"); }
        assert_eq!((by("a.exe"), by("noending")), (None, None));
        assert_eq!(by_start("#!/usr/bin/env python3\n").map(|n| LANGS[n].name), Some("Python"));
        for (i, l) in LANGS.iter().enumerate() { assert_eq!(by_name(l.name), Some(i), "{} is there twice", l.name); for e in l.ends.split(' ') { assert!(LANGS[..i].iter().all(|x| x.ends.split(' ').all(|y| y != e)), "{e} is there twice"); } }
    }
    /// Whatever stands there, no language falls over it, and nothing is lost.
    #[test]
    fn nothing_breaks_it() {
        let mut d = crate::monkey::Dice(77);
        let bits = ["\"", "'", "`", "${", "{", "}", "(", ")", "[", "]", "/*", "*/", "//", "#", "<", "</", ">", "/>", "<!--", "-->", "<script>", "</script>", "<style>", "```", "~~~rust", "\\", "\\u{", "r#\"", "R\"(", "[[", "--[=[", "$", "$(", "%", "@", "&", ";", ":", " ", " ", "\n", "\n", "a", "if", "ü", "👩‍💻", "0x", "1.", ".5e", "\"\"\"", "'''", "<?php", "?>", "=", "-", "r", "br", "\t", "'a"];
        for lang in LANGS {
            for _ in 0..60 {
                let s: String = (0..60).map(|_| d.one(&bits)).collect();
                read(lang.name, &s);
            }
        }
    }
}
