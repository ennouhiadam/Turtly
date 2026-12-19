use crate::ast::RoundMode;
use crate::value::Number;

#[derive(Debug, Clone, PartialEq)]
pub enum Constant {
    Number(Number),
    Text(String),
    Bool(bool),
    Null,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Builtin {
    Output,
    OutputNl,
    Input,
    Len,
    Str,
    Int,
    Float,
    Flt,
    Bool,
    Boolean,
    Abs,
    Floor,
    Ceil,
    Sqrt,
    Min,
    Max,
    Range,
    Round,
    Random,
    Sleep,
    Sin,
    Cos,
    Tan,
    Log,
    Exp,
    Clamp,
    Now,
    Assert,
    AssertEq,
}

impl Builtin {
    pub fn name(self) -> &'static str {
        match self {
            Builtin::Output => "output",
            Builtin::OutputNl => "output.nl",
            Builtin::Input => "input",
            Builtin::Len => "len",
            Builtin::Str => "str",
            Builtin::Int => "int",
            Builtin::Float => "float",
            Builtin::Flt => "flt",
            Builtin::Bool => "bool",
            Builtin::Boolean => "boolean",
            Builtin::Abs => "abs",
            Builtin::Floor => "floor",
            Builtin::Ceil => "ceil",
            Builtin::Sqrt => "sqrt",
            Builtin::Min => "min",
            Builtin::Max => "max",
            Builtin::Sleep => "sleep",
            Builtin::Sin => "sin",
            Builtin::Cos => "cos",
            Builtin::Tan => "tan",
            Builtin::Log => "log",
            Builtin::Exp => "exp",
            Builtin::Clamp => "clamp",
            Builtin::Now => "now",
            Builtin::Range => "range",
            Builtin::Round => "round",
            Builtin::Random => "random",
            Builtin::Assert => "assert",
            Builtin::AssertEq => "assert_eq",
        }
    }

    pub fn arity(self) -> (usize, usize) {
        match self {
            Builtin::Output | Builtin::OutputNl => (0, 255),
            Builtin::Input => (0, 1),
            Builtin::Len
            | Builtin::Str
            | Builtin::Int
            | Builtin::Float
            | Builtin::Flt
            | Builtin::Bool
            | Builtin::Boolean
            | Builtin::Abs
            | Builtin::Floor
            | Builtin::Ceil
            | Builtin::Sqrt
            | Builtin::Round => (1, 1),
            Builtin::Min | Builtin::Max | Builtin::Range => (2, 2),
            Builtin::Random => (1, 2),
            Builtin::Sleep
            | Builtin::Sin
            | Builtin::Cos
            | Builtin::Tan
            | Builtin::Log
            | Builtin::Exp => (1, 1),
            Builtin::Clamp => (3, 3),
            Builtin::Now => (0, 0),
            Builtin::Assert => (1, 2),
            Builtin::AssertEq => (2, 2),
        }
    }
}

pub fn builtin_by_name(name: &str) -> Option<Builtin> {
    Some(match name {
        "output" => Builtin::Output,
        "output.nl" => Builtin::OutputNl,
        "input" => Builtin::Input,
        "len" => Builtin::Len,
        "str" => Builtin::Str,
        "int" => Builtin::Int,
        "float" => Builtin::Float,
        "flt" => Builtin::Flt,
        "bool" => Builtin::Bool,
        "boolean" => Builtin::Boolean,
        "abs" => Builtin::Abs,
        "floor" => Builtin::Floor,
        "ceil" => Builtin::Ceil,
        "sqrt" => Builtin::Sqrt,
        "min" => Builtin::Min,
        "max" => Builtin::Max,
        "range" => Builtin::Range,
        "round" => Builtin::Round,
        "random" => Builtin::Random,
        "sleep" => Builtin::Sleep,
        "sin" => Builtin::Sin,
        "cos" => Builtin::Cos,
        "tan" => Builtin::Tan,
        "log" => Builtin::Log,
        "exp" => Builtin::Exp,
        "clamp" => Builtin::Clamp,
        "now" => Builtin::Now,
        "assert" => Builtin::Assert,
        "assert_eq" => Builtin::AssertEq,
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Len,
    Contains,
    Cap,
    Caps,
    Up,
    Low,
    Count,
    Find,
    Add,
    Remove,
    FileCreate,
    FileTrash,
    List,
    Write,
    Read,
    ListInsert,
    ListPop,
    ListSort,
    ListMap,
    ListFilter,
    ListReduce,
    ListSum,
    ListKeys,
    ListValues,
    ListEnumerate,
    Split,
    Join,
    Trim,
    Replace,
    StartsWith,
    EndsWith,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Method::Len => "len",
            Method::Contains => "contains",
            Method::Cap => "cap",
            Method::Caps => "caps",
            Method::Up => "up",
            Method::Low => "low",
            Method::Count => "count",
            Method::Find => "find",
            Method::Add => "add",
            Method::Remove => "remove",
            Method::FileCreate => "file.create",
            Method::FileTrash => "file.trash",
            Method::List => "list",
            Method::Write => "write",
            Method::Read => "read",
            Method::ListInsert => "insert",
            Method::ListPop => "pop",
            Method::ListSort => "sort",
            Method::ListMap => "map",
            Method::ListFilter => "filter",
            Method::ListReduce => "reduce",
            Method::ListSum => "sum",
            Method::ListKeys => "keys",
            Method::ListValues => "values",
            Method::ListEnumerate => "enumerate",
            Method::Split => "split",
            Method::Join => "join",
            Method::Trim => "trim",
            Method::Replace => "replace",
            Method::StartsWith => "starts_with",
            Method::EndsWith => "ends_with",
        }
    }

    pub fn by_name(name: &str) -> Option<Method> {
        Some(match name {
            "len" => Method::Len,
            "contains" => Method::Contains,
            "cap" => Method::Cap,
            "caps" => Method::Caps,
            "up" => Method::Up,
            "low" => Method::Low,
            "count" => Method::Count,
            "find" => Method::Find,
            "add" => Method::Add,
            "remove" => Method::Remove,
            "file.create" => Method::FileCreate,
            "file.trash" => Method::FileTrash,
            "list" => Method::List,
            "write" => Method::Write,
            "read" => Method::Read,
            "insert" => Method::ListInsert,
            "pop" => Method::ListPop,
            "sort" => Method::ListSort,
            "map" => Method::ListMap,
            "filter" => Method::ListFilter,
            "reduce" => Method::ListReduce,
            "sum" => Method::ListSum,
            "keys" => Method::ListKeys,
            "values" => Method::ListValues,
            "enumerate" => Method::ListEnumerate,
            "split" => Method::Split,
            "join" => Method::Join,
            "trim" => Method::Trim,
            "replace" => Method::Replace,
            "starts_with" => Method::StartsWith,
            "ends_with" => Method::EndsWith,
            _ => return None,
        })
    }

    pub fn arity(self) -> (usize, usize) {
        match self {
            Method::Len | Method::Cap | Method::Caps | Method::Up | Method::Low => (0, 0),
            Method::List
            | Method::Read
            | Method::ListPop
            | Method::ListSort
            | Method::ListKeys
            | Method::ListValues
            | Method::ListEnumerate
            | Method::ListSum => (0, 0),
            Method::ListInsert => (2, 2),
            Method::ListMap
            | Method::ListFilter
            | Method::ListReduce
            | Method::Split
            | Method::StartsWith
            | Method::EndsWith => (1, 1),
            Method::Replace => (2, 2),
            Method::Join => (0, 1),
            Method::Trim => (0, 0),
            Method::FileCreate => (1, 2),
            Method::Contains
            | Method::Count
            | Method::Find
            | Method::Add
            | Method::Remove
            | Method::FileTrash
            | Method::Write => (1, 1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundOp {
    Near(u32),
    Cut(u32),
}

impl From<RoundMode> for RoundOp {
    fn from(value: RoundMode) -> Self {
        match value {
            RoundMode::Near(n) => RoundOp::Near(n),
            RoundMode::Cut(n) => RoundOp::Cut(n),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CompareOp {
    pub fn from_op(op: Op) -> Option<Self> {
        Some(match op {
            Op::Eq => CompareOp::Eq,
            Op::Ne => CompareOp::Ne,
            Op::Lt => CompareOp::Lt,
            Op::Le => CompareOp::Le,
            Op::Gt => CompareOp::Gt,
            Op::Ge => CompareOp::Ge,
            _ => return None,
        })
    }

    pub fn to_op(self) -> Op {
        match self {
            CompareOp::Eq => Op::Eq,
            CompareOp::Ne => Op::Ne,
            CompareOp::Lt => Op::Lt,
            CompareOp::Le => Op::Le,
            CompareOp::Gt => Op::Gt,
            CompareOp::Ge => Op::Ge,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Const(u32),
    Null,
    True,
    False,

    LoadGlobal(u32),
    StoreGlobal(u32),
    LoadLocal(u32),
    StoreLocal(u32),

    Pop,
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    Neg,
    Pos,
    Not,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    NotIn,
    JumpIfFalse(u32),
    JumpIfFalseKeep(u32),
    JumpIfTrue(u32),
    JumpIfTrueKeep(u32),
    Jump(u32),

    Call {
        function: u32,
        argc: u16,
    },
    CallBuiltin {
        builtin: Builtin,
        argc: u16,
    },
    CallMethod {
        method: Method,
        argc: u16,
    },
    CallValue {
        argc: u16,
    },
    MakeClosure {
        function: u32,
        capture_count: u16,
    },
    Return,
    ReturnNull,
    Halt,

    MakeDict(u16),
    MakeList(u16),
    MakeRecord {
        name: u32,
        fields: u16,
    },
    MakeEnum {
        name: u32,
        case: u32,
    },
    MakeKeyedDict(u16),
    Freeze,
    ToPath,
    IndexGet,
    FieldGet(u32),
    FieldSet(u32),
    IndexSet,

    MakeIter(u32),
    IterNext {
        iter_slot: u32,
        var_slot: u32,
        var_is_global: bool,
        end: u32,
    },

    Fail(u32),
    RuntimeErrorToValue {
        dest: u32,
        global: bool,
    },
    Round(RoundOp),

    CompareLocalConstJump {
        slot: u32,
        constant: u32,
        cmp: CompareOp,
        target: u32,
    },
    CompareGlobalConstJump {
        slot: u32,
        constant: u32,
        cmp: CompareOp,
        target: u32,
    },

    CompareLocalConstReturnLocal {
        slot: u32,
        constant: u32,
        cmp: CompareOp,
        target: u32,
        return_slot: u32,
    },

    AddReturn,
    AddLocalConst {
        slot: u32,
        constant: u32,
    },
    AddGlobalConst {
        slot: u32,
        constant: u32,
    },
    SubLocalConst {
        slot: u32,
        constant: u32,
    },
    SubGlobalConst {
        slot: u32,
        constant: u32,
    },
    AddLocalConstStoreLocal {
        dest: u32,
        slot: u32,
        constant: u32,
    },
    AddGlobalConstStoreGlobal {
        dest: u32,
        slot: u32,
        constant: u32,
    },
    AddLocalLocalStoreLocal {
        dest: u32,
        left: u32,
        right: u32,
    },
    AddGlobalGlobalStoreGlobal {
        dest: u32,
        left: u32,
        right: u32,
    },
    ReturnLocal(u32),
    ReturnGlobal(u32),
    Call1Local {
        function: u32,
        slot: u32,
    },
    Call1Global {
        function: u32,
        slot: u32,
    },
    Call1Const {
        function: u32,
        constant: u32,
    },
    Call1LocalSubConst {
        function: u32,
        slot: u32,
        constant: u32,
    },
    Call1GlobalSubConst {
        function: u32,
        slot: u32,
        constant: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExceptionEntry {
    pub start: u32,

    pub end: u32,

    pub dest: u32,

    pub stack_depth: u32,
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub arity: u16,
    pub max_locals: u32,
    pub code: Vec<Op>,

    pub lines: Vec<u32>,
    pub exceptions: Vec<ExceptionEntry>,

    pub local_names: Vec<String>,
}

impl Function {
    pub fn line_at(&self, pc: usize) -> u32 {
        self.lines
            .get(pc)
            .copied()
            .or_else(|| self.lines.last().copied())
            .unwrap_or(1)
    }
}

#[derive(Debug, Clone)]
pub struct Program {
    pub main: Function,
    pub functions: Vec<Function>,
    pub constants: Vec<Constant>,
    pub global_count: u32,

    pub global_names: Vec<String>,
    pub source: String,
}

impl Program {
    pub fn instruction_count(&self) -> usize {
        self.main.code.len() + self.functions.iter().map(|f| f.code.len()).sum::<usize>()
    }
}
