use crate::value::Number;

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub line: u32,
}

impl Expr {
    pub fn new(kind: ExprKind, line: u32) -> Self {
        Self { kind, line }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    NotIn,
    And,
    Or,
}

impl BinaryOp {
    pub fn spelling(self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::FloorDiv => "~/",
            BinaryOp::Mod => "%",
            BinaryOp::Pow => "**",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::In => "in",
            BinaryOp::NotIn => "not in",
            BinaryOp::And => "and",
            BinaryOp::Or => "or",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Pos,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundMode {
    Near(u32),
    Cut(u32),
}

#[derive(Debug, Clone)]
pub struct CallArg {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Number(Number),
    Text(String),
    Bool(bool),
    Null,
    Var(String),
    List(Vec<Expr>),
    KeyedList(Vec<(Expr, Expr)>),
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    FieldGet {
        receiver: Box<Expr>,
        field: String,
    },
    MethodCall {
        receiver: Box<Expr>,
        method: String,
        args: Vec<Expr>,
    },
    Call {
        name: String,
        args: Vec<CallArg>,
    },
    CallValue {
        value: Box<Expr>,
        args: Vec<CallArg>,
    },
    Round {
        value: Box<Expr>,
        mode: RoundMode,
    },
    Unary {
        op: UnaryOp,
        value: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Plain,
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub default: Option<Expr>,
}

#[derive(Debug, Clone)]
pub struct MatchCase {
    pub patterns: Vec<Pattern>,
    pub body: Vec<Stmt>,
    pub line: u32,
}

#[derive(Debug, Clone)]
pub enum Pattern {
    Wildcard,
    Enum { name: String, case: String },
    Null,
    Bool(bool),
    Number(Number),
    Text(String),
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub line: u32,
}

impl Stmt {
    pub fn new(kind: StmtKind, line: u32) -> Self {
        Self { kind, line }
    }
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Let {
        name: String,
        op: AssignOp,
        value: Expr,
    },
    PathDecl {
        name: String,
        value: Expr,
    },
    DictDecl {
        name: String,
        items: Vec<Expr>,
    },
    ListDecl {
        name: String,
        items: Vec<Expr>,
    },
    KeyedDictDecl {
        name: String,
        entries: Vec<(Expr, Expr)>,
    },
    Const {
        name: String,
        value: Expr,
    },
    ConstPath {
        name: String,
        value: Expr,
    },
    IndexSet {
        base: Expr,
        index: Expr,
        value: Expr,
    },
    FieldSet {
        receiver: Expr,
        field: String,
        value: Expr,
    },
    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        else_body: Option<Vec<Stmt>>,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
    },
    For {
        name: String,
        iterable: Expr,
        body: Vec<Stmt>,
    },
    Func {
        name: String,
        params: Vec<Param>,
        body: Vec<Stmt>,
    },
    Global(Vec<String>),
    Match {
        subject: Expr,
        cases: Vec<MatchCase>,
    },
    Return(Option<Expr>),
    Break,
    Continue,
    Pass,
    Stop,
    SuppressBlock(Vec<Stmt>),
    TryCatch {
        try_body: Vec<Stmt>,
        catch_name: String,
        catch_body: Vec<Stmt>,
    },
    Import {
        path: String,
        line: u32,
    },
    Export {
        declaration: Box<Stmt>,
    },
    RecordDecl {
        name: String,
        fields: Vec<String>,
    },
    EnumDecl {
        name: String,
        cases: Vec<String>,
    },
    Expr(Expr),
}
