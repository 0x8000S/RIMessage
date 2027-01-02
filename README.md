# RIMessage [开发中]

一个从零实现的 Rust 即时通讯系统：自定义 JSON over TCP 协议、双连接（请求 + 推送）会话模型、多线程服务端，以及基于 CPUI 的桌面客户端 R3Client。

> ！README由DeepSeek Harness编写，实际代码由我编写

当前进度:

> R5.0-我们终于可以记住你了!

- 完成服务端与客户端的持久化
- 完成客户端的设置，包括外观设置与高级功能设置
- 优化了头像在暗色模式下的显示

## 项目结构

| crate        | 职责                                                                |
| ------------ | ------------------------------------------------------------------- |
| `Message`  | 网络协议、数据模型、JSON 行协议收发工具；服务端和客户端共用         |
| `Server`   | 多线程 TCP 服务端：握手、观察池、在线池、消息路由、用户/好友/群数据 |
| `R3Client` | 基于 CPUI 0.5.0 的桌面客户端                                        |

早期基于 iced 的客户端已从当前工作区移除，旧实现保留在 git 历史中（例如 `R4.0` 标签）。

### 当前功能

- **账号**：注册、UID + 密码登录；事务/推送连接失败可重试。
- **好友**：按 UID 搜索、发送好友申请、同意/拒绝、删除好友、私聊。
- **群组**：创建、邀请入群、主动申请入群、成员列表、权限调整、踢出、退群、解散。
- **消息**：私聊、群聊、服务端 fan-out、离线消息补发、群状态推送。
- **客户端**：登录/注册、聊天、群组、搜索、请求四个主页面；统一请求队列和空状态。

### 快速开始

需要 Rust 1.89+（edition 2024；CPUI 0.5.0 的最低 Rust 版本）。

```bash
# 1. 启动服务端，默认监听 0.0.0.0:7878
cargo run -p Server

# 2. 启动客户端，默认连接 127.0.0.1:7878
cargo run -p R3Client

# 3. 连接局域网内其他地址（例如 192.168.1.70）
cargo run -p R3Client -- 192.168.1.70:7878
```

局域网测试时请放行 TCP 7878（例如 `ufw allow 7878/tcp`，或只允许 `192.168.1.0/24`）。服务端目前只适合本地/局域网测试，不要把 7878 映射到公网。

> 首次打开客户端时先注册账号，拿到 UID 后登录。登录成功会再建立一条推送连接，随后进入主界面。

---

## 1. 总览架构

```mermaid
flowchart LR
    subgraph Client["R3Client（CPUI 客户端）"]
        UI["Login / Main<br/>页面与共享状态"]
        SYNC["sync 线程<br/>读取 NPushStream"]
        REQ["请求 TCP 连接"]
        PUSH["推送 TCP 连接"]
    end

    subgraph Server["Server（多线程）"]
        LSN["TcpListener<br/>0.0.0.0:7878"]
        HR["handling_request<br/>握手阶段"]
        OB["ObserverPool<br/>等待两条流"]
        ON["OnlinePool<br/>在线连接与消息路由"]
        CI["ConnectInstance<br/>req_thread / push 线程"]
        USM["UserManagement<br/>用户 · 好友 · 群 · token"]
        OFF["OfflineMessagePool<br/>离线消息"]
    end

    subgraph Proto["Message crate（共享协议）"]
        LOGIN["LoginRequest / ReturnNLoginReq"]
        BIZ["NReq / NReqSigle / NReturnReq"]
        PE["NPushStream"]
        TYPES["User / Group 数据模型"]
    end

    UI -->|"注册 / 登录"| REQ
    REQ -->|"LoginRequest"| LSN
    LSN --> HR
    HR -->|"add_observer"| OB
    HR -->|"ConversionBoost"| OB
    HR -->|"ConversionSendStream"| OB
    OB -->|"watch 配对完成"| ON
    ON -->|"add_instance"| CI
    REQ <-->|"NReq / NReturnReq"| CI
    CI -->|"NPushStream"| PUSH
    PUSH --> SYNC
    SYNC --> UI
    ON <--> USM
    ON -->|"目标不在线"| OFF
    OFF -->|"上线补发"| ON
    Client -.->|"依赖"| Proto
    Server -.->|"依赖"| Proto
```

**解释**：

- `Message` 是协议和模型的单一来源，客户端和服务端都直接依赖它。
- `R3Client` 的 `Login` 负责注册/登录与双连接握手；成功后在 `Main` 里由 `sync` 线程持续读取 `NPushStream`，更新共享状态并唤醒 UI。主界面的各个子页面只返回 `ActionR3`，由 `Main::action_exec` 统一发请求或更新本地状态。
- `Server` 的监听线程为每个新 TCP 连接创建一个 `handling_request` 线程；握手完成后，两条 TCP 分别成为请求流和推送流，经 `ObserverPool` 配对后进入 `OnlinePool`，由 `ConnectInstance` 的 `req_thread` 和 push 线程接管。
- 用户、好友、群组和 token 都保存在 `UserManagement`；`OnlinePool` 负责消息路由和离线池。

---

## 2. 协议定义

`Message` crate 是协议的单一来源。传输层是**一行一条 JSON 的 TCP**：`send` 序列化后追加 `\n`，`receive` 按行读取；对端关闭或读取出错时 `receive` 返回哨兵字符串 `"OVER"`。

协议分成**登录轨道**、**业务轨道**和**推送轨道**。

### 登录轨道

```rust
pub struct LoginRequest {
    pub uid: UserId,
    pub password: String,
    pub name: String,
    pub state: LoginReqState,
}

pub enum LoginReqState {
    SignUp,
    Login,
    ConversionBoost,
    ConversionSendStream(String),
}

pub enum ReturnNLoginReq {
    OK(UserInfo, String),          // 用户信息 + 观察者 token
    UserNotFound,
    PasswordError,
    UserCreateOK(UserId),
    ConversionBoostSuccessful,
    ConversionSendStreamSuccessful,
    ConversionBoostFail,
    ConversionSendStreamFail,
}
```

注册、登录、升级请求流、注册推送流全部走这条轨道，用完即结束。登录返回的 `String` 是服务端在 `ObserverPool` 里创建的 token，用于绑定两条 TCP 连接。

### 业务轨道

```rust
pub enum NReq {
    GetUserFromUid(UserId),
    Single(NReqSigle),
    CreateGroup(String),
    GetGroupFromId(GroupId),
    GetGroupRefFromId(GroupId),
    GetGroupMember(GroupId),
}

pub enum NReqSigle {
    Send(TargetAddress, ChatMessage),
    AddFriendReq(UserId),
    SureFriendReq(UserId, String),
    InviteGroupReq(UserId, GroupId),
    SureGroupReq(GroupId, String),
    RemoveUnitFromGroup(UserId, GroupId),
    SetGroupUnitPermission(GroupId, UserId, GroupPermission),
    DisbandGroup(GroupId),
    RemoveSelfFromGroup(GroupId),
    RemoveFriend(UserId),
    IntoGroupReq(GroupId),
    SureIntoGroupReq(UserId, GroupId),
}

pub enum NReturnReq {
    GetUserFromUid(Option<UserRef>),
    CreateGroup(GroupRef),
    GetGroupFromId(Option<GroupHeader>),
    GetGroupRefFromId(Option<GroupRef>),
    GetGroupMember(Option<GroupMember>),
}
```

`NReq::Single` 里的多数操作是**单向往上**的：请求发出去后没有 `NReturnReq` 应答，结果通过推送轨道回来。只有 `Get*`、`CreateGroup` 这类查询/创建会立即在请求连接上返回。

### 推送轨道

```rust
pub enum NPushStream {
    Send(FromAddress, ChatMessage),
    AddFriendReq(UserId, String),
    SureFriendReq(UserId),
    InviteGroupReq(UserId, GroupRef, String),
    SureGroupReq(UserId, GroupId),
    RemoveUnitFromGroup(UserId, GroupId, UserId),
    UpdateGroup(GroupId, Option<GroupHeader>),
    RemoveFriend(UserId),
    IntoGroupReq(UserId, GroupRef),
}
```

`NPushStream` **只有服务端能发**，客户端被动接收。好友申请、群邀请、群消息、群成员变化都从这里下来。

### 数据模型

```rust
pub struct UserInfo {
    pub uid: UserId,
    pub name: String,
    pub friend: Vec<UserRef>,
    pub password: String,
    pub group: Vec<GroupRef>,
}

pub struct UserRef {
    pub uid: UserId,
    pub name: String,
    pub friend: Vec<UserId>,
}

pub struct GroupHeader {
    pub id: GroupId,
    pub name: String,
    pub user: Vec<GroupUnit>,
}

pub struct GroupRef {
    pub boss: UserId,
    pub name: String,
    pub id: GroupId,
    pub user: Vec<UserId>,
}

pub struct GroupUnit {
    pub user: UserRef,
    pub permission: GroupPermission,
}

pub struct GroupMember {
    pub id: GroupId,
    pub member: Vec<GroupUnit>,
}

pub enum GroupPermission {
    Chat,
    Administrator,
    All,
}

pub struct ChatMessage {
    pub sender: UserRef,
    pub message: String,
}

pub enum TargetAddress {
    User(UserId),
    Group(GroupId),
}

pub enum FromAddress {
    User(UserId),
    Group(GroupId, UserId),
}
```

几条约定：

- `GroupHeader` 是**服务端权威数据**，包含完整成员条目；`GroupRef` 是发给普通用户的**轻量快照**（只有成员 UID 列表和群主）。每个用户的 `UserInfo.group` 里保存的是 `GroupRef`。
- `GroupUnit` 是一条成员记录（`UserRef` + 权限），`GroupMember` 是成员表的容器。客户端打开群信息时通过 `GetGroupMember` 拉取完整成员表。
- `GroupPermission` 按 `Chat < Administrator < All` 派生排序：`Chat` 是普通成员，`All` 是群主。服务端的部分权限判断直接用这个顺序比较。
- `TargetAddress` 表示“发给谁”，`FromAddress` 表示“从哪来”。`FromAddress::Group(group_id, sender_uid)` 同时带群 ID 和发送者，客户端据此把消息归档到对应的群会话。
- `ChatMessage.sender` 虽然由客户端带上，但服务端处理 `Send` 时会用连接身份重新覆盖（见[第 12 节](#12-安全模型身份权限与-token)）。

---

## 3. 注册 → 登录 → 双连接握手（完整时序）

```mermaid
sequenceDiagram
    autonumber
    participant C as R3Client Login
    participant S as Server :7878
    participant H as handling_request
    participant OP as ObserverPool
    participant ON as OnlinePool

    C->>S: 新 TCP 连接
    S->>H: spawn 线程
    C->>H: LoginRequest(state = SignUp)
    H-->>C: ReturnNLoginReq::UserCreateOK(uid)
    C->>H: LoginRequest(state = Login, uid, password)
    H->>H: find_user + 校验密码
    H->>OP: add_observer(uid) → token
    H-->>C: ReturnNLoginReq::OK(UserInfo, token)
    C->>H: LoginRequest(state = ConversionBoost, uid)
    H->>OP: oci.add_req(req_tcp)
    H-->>C: ConversionBoostSuccessful
    Note over H: 当前连接交给 ObserverPool，handling_request 线程结束
    C->>S: 新建第二条 TCP 连接
    S->>H: spawn 线程
    C->>H: LoginRequest(state = ConversionSendStream(token), uid)
    H->>OP: 查找 OCI 并校验 token
    H->>OP: oci.add_push(push_tcp)
    H-->>C: ConversionSendStreamSuccessful
    Note over OP: observe()：两条流都到位，发出 MOP::Boost(uid)
    loop 每 800ms
        OP->>ON: watch() 取出两条流，add_instance
    end
    C->>ON: 之后的 NReq 走请求 TCP
    ON-->>C: NReturnReq / NPushStream
```

**解释**：整个握手分七步。

1. **注册**：在第一条 TCP 上发 `SignUp`，服务端创建 `UserInfo`、分配 UID，返回 `UserCreateOK(uid)`。
2. **登录**：同一条 TCP 上发 `Login`。服务端校验 UID 和密码，成功后向 `ObserverPool` 添加一个 `ObserveConnectionInstance`（OCI）并生成 UUID token，返回 `OK(UserInfo, token)`。
3. **升级事务流**：同一条 TCP 上发 `ConversionBoost`。服务端找到 OCI，返回 `ConversionBoostSuccessful`，把当前 TCP 记作 `req_stream`，然后该连接的 `handling_request` 线程结束——它不再负责这个连接。
4. **注册推送流**：客户端新建第二条 TCP，发 `ConversionSendStream(token)`。服务端校验 OCI 和 token，返回 `ConversionSendStreamSuccessful`，把新 TCP 记作 `push_stream`，该握手线程结束。
5. **配对**：两条流都到位时 `observe()` 向观察池通道发 `MOP::Boost(uid)`；watch 线程按周期取出并迁移到 `OnlinePool`。
6. **业务阶段**：请求 TCP 由 `ConnectInstance::req_thread` 读取 `NReq`，推送 TCP 由 push 线程写入 `NPushStream`。
7. **断开**：客户端关闭 TCP，请求线程检测到 `"OVER"` 并上报 `Close(uid)`，详见[第 8 节](#8-断开清理时序)。

失败分支：登录时 UID 不存在返回 `UserNotFound`、密码错误返回 `PasswordError`；升级/推送阶段找不到 OCI 或 token 不匹配返回对应的 `*Fail`。R3Client 对后两类失败会弹出 `RequestConnectFail` / `PushConnectFail` 重试对话框；只有登录和两段连接都成功，`login()` 才返回 `true` 进入主界面；注册只负责拿到 UID。

`handling_request` 还保留了一个调试入口：在握手连接上直接发送字面量 `GetServerState\n`（不是 JSON）会返回 `ServerState { user, online, obse }` 快照；R3Client 不使用它。

---

## 4. 观察池：连接配对的状态机

`ObserverPool` 里保存的是还没凑齐两条流的连接：

```rust
pub struct ObserveConnectionInstance {
    push_stream: Option<TcpStream>,
    req_stream: Option<TcpStream>,
    pub token: String,
    send: Sender<MOP>,
    uid: u64,
}
```

```mermaid
stateDiagram-v2
    state "等待配对" as Wait
    state "事务流到位" as ReqReady
    state "推送流到位" as PushReady
    state "配对就绪" as Ready
    state "已迁入 OnlinePool" as Pooled

    [*] --> Wait: Login 成功，创建 OCI 与 token
    Wait --> ReqReady: ConversionBoost，req_stream = Some
    Wait --> PushReady: ConversionSendStream，push_stream = Some
    ReqReady --> Ready: add_push，observe()
    PushReady --> Ready: add_req，observe()
    Ready --> Pooled: 发出 Boost 事件，由 watch 迁移入池
    Pooled --> [*]
```

**解释**：

- `add_observer` 创建 OCI、生成 token 并插入 `observer_pool`；后到的 `add_req` / `add_push` 各自填上一条流。
- `observe()` 只在**两条流都是 `Some`** 时向通道发送 `MOP::Boost(uid)`。因此两条流到达的顺序无关紧要：先请求后推送、先推送后请求，最终都会触发一次 Boost。
- token 在 `ConversionSendStream` 阶段校验；token 不匹配或 OCI 不存在都不会登记推送流。
- 这里的状态图描述的是语义状态；当前实现不是定时扫描 OCI，而是由 `observe()` 发送事件、`watch()` 用 `recv.try_recv()` 消费（见下一节）。
- 同一 UID 再次登录时，`insert` 会用新的 OCI 覆盖旧的，旧 token 随之失效。

---

## 5. 池迁移流程

```mermaid
flowchart TD
    A["watch 线程（每 800ms）"] --> B["锁定 ObserverPool"]
    B --> C{"recv.try_recv 取到 MOP::Boost(uid)？"}
    C -->|"否"| Z["释放锁，等待下一轮"]
    C -->|"是"| D["find_observer(uid)<br/>取出 push_stream 和 req_stream"]
    D --> E["锁定 OnlinePool<br/>add_instance(push, req, uid)"]
    E --> F["创建 ConnectInstance / ConnectBall<br/>补发离线消息，run() 启动 work"]
    F --> G["observer_pool.remove(uid)"]
    G --> C
```

**解释**：

- watch 线程是 `Server::listener` 启动的后台循环，每 800ms 调一次 `ObserverPool::watch()`。
- `watch()` 从 `MOP` 通道取出 `Boost(uid)`，在 OCI 上 `take()` 出两条流，交给 `OnlinePool::add_instance`。
- `add_instance` 创建 `ConnectInstance` 和 `ConnectBall`，先检查 `OfflineMessagePool` 里是否有这个用户积压的消息，然后 `ConnectBall::run()` 启动工作线程，把 `ConnectBall` 插入 `pool`。
- 迁移完成后 OCI 从观察池移除。当前实现是**消费通道事件、逐条迁移**，不再遍历整个观察池；`observe()` 负责在两条流到齐时发事件，`watch()` 负责搬运。

---

## 6. 在线池的线程模型

`OnlinePool` 自己持有三个池/通道相关的东西：

```rust
pub struct OnlinePool {
    pool: HashMap<u64, ConnectBall>,
    usm: Arc<Mutex<UserManagement>>,
    ssender: Sender<CIMessage>,
    srevc: Receiver<CIMessage>,
    offline_pool: OfflineMessagePool,
}
```

服务端线程可以分成两层：

| 线程                          | 创建位置                  | 职责                                                                                                |
| ----------------------------- | ------------------------- | --------------------------------------------------------------------------------------------------- |
| accept / `handling_request` | `Server::listener`      | 每个新 TCP 连接一个线程；握手完成后交出流并结束                                                     |
| watch                         | `Server::listener`      | 每 800ms 执行一次 `ObserverPool::watch()`，迁移配对完成的连接                                     |
| message_stream 循环           | `Server::listener`      | 每 1ms 锁一次 `OnlinePool`，调用 `message_stream()` 处理内部事件                                |
| work                          | `ConnectBall::run`      | 启动器：从 `ConnectInstance` 取流，spawn 出 push 和 req 两个线程后结束                            |
| push 线程                     | `ConnectInstance::work` | 从连接私有通道收 `CIMessage::Push`，序列化写到推送 TCP；收到 `SystemReq::Close` 时回 ACK 并退出 |
| req_thread                    | `ConnectInstance::work` | 阻塞读请求 TCP，处理 `NReq`，写回 `NReturnReq`；退出时向 `OnlinePool` 发 `Close(uid)`       |

通道的方向如下：

```text
req_thread --CIMessage::Req/Close--> OnlinePool.ssender
OnlinePool.message_stream --CIMessage::Push--> ConnectBall.send --> ConnectInstance.recv --> push 线程 --> 推送 TCP
```

- **`CIMessage` 是服务端内部消息**，不是线上协议。它有 `Close(uid)`、`Req(ReqCIMessage)`、`Push(PushCIMessage)` 三种，用来在请求线程、路由循环和推送线程之间传递工作。
- `ConnectInstance` 的 `sender` 是 `OnlinePool.ssender` 的克隆；`recv` 则是 `ConnectBall` 为该用户创建的一条私有通道的接收端。
- `message_stream()` 是 `OnlinePool` 的方法，由监听线程循环调用。它用 `try_recv()` 排空事件队列：
  - 收到 `Close(uid)`：向该用户的 ConnectBall 投递 `Push(SystemReq(Close))`，并把 `willremove` 置为 `true`；
  - 收到 `Push(SystemReq(ACK(uid)))`：若该连接标记了 `willremove`，就从 `pool` 移除；
  - 收到 `Req(...)`：执行好友、群、消息等实际路由（见第 7 节和第 9 节）。
- 用户不在线时，`send_push_msg` 会把要推送的 `CIMessage` 存到 `OfflineMessagePool`；下次 `add_instance` 时通过 `ConnectBall::run` 前面的参数把这些消息重新送入该用户自己的通道。
- 离线池只保存**推送消息**，不会保存用户操作的历史记录；服务端重启会清空。

---

## 7. `req_thread` 的内部循环

```mermaid
flowchart TD
    A["receive 阻塞读一行"] --> B{"返回值是 OVER 或 JSON 解析失败？"}
    B -->|"是"| Z["退出循环<br/>外层发送 CIMessage::Close(uid)"]
    B -->|"否，得到 NReq"| C{"匹配 NReq"}
    C -->|"GetUserFromUid / GetGroup* / CreateGroup"| D["访问 UserManagement<br/>直接写回 NReturnReq"]
    C -->|"Single(x)"| E["校验权限、更新数据<br/>CIMessage::Req 送入 OnlinePool 通道"]
    E --> F["message_stream 处理<br/>产生推送或广播"]
    D --> A
    F --> A
```

`req_thread` 是一个同步的请求-响应循环。查询/创建类请求在请求连接上直接返回；`Single` 里的操作大多在 `req_thread` 里完成鉴权与数据变更，再把 `CIMessage::Req` 入队，真正的推送由 `OnlinePool::message_stream` 完成，从而避免请求线程阻塞在别人的推送或离线池上。

**查询/创建类：**

| `NReq`                   | 服务端行为                                      | 返回                                                |
| -------------------------- | ----------------------------------------------- | --------------------------------------------------- |
| `GetUserFromUid(uid)`    | `usm.find_user_ref(uid)`                      | `NReturnReq::GetUserFromUid(Option<UserRef>)`     |
| `CreateGroup(name)`      | `usm.create_group(uid, name)`，创建者成为群主 | `NReturnReq::CreateGroup(GroupRef)`               |
| `GetGroupFromId(gid)`    | `usm.get_group(gid)`                          | `NReturnReq::GetGroupFromId(Option<GroupHeader>)` |
| `GetGroupRefFromId(gid)` | `usm.get_group_ref(gid)`                      | `NReturnReq::GetGroupRefFromId(Option<GroupRef>)` |
| `GetGroupMember(gid)`    | `usm.get_group(gid)` 后取成员表               | `NReturnReq::GetGroupMember(Option<GroupMember>)` |

**`NReqSigle` 类：**

| 请求                                         | 服务端校验与处理                                                                                                                          | 后续推送                                                               |
| -------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| `Send(target, msg)`                        | 用连接 `uid` 查出真实 `UserRef` 覆盖 `sender`；群消息额外用 `get_unit(gid, uid)` 校验成员身份；入队 `ReqCIMessage::Send`        | 私聊推给目标；群聊 fan-out 给全体成员（含发送方）                      |
| `AddFriendReq(target)`                     | 在 `invite_friend_token_map` 查找/创建无序请求对，复用或生成 token；入队 `ReqAddFriend(uid, target, token)`                           | 给 `target` 推 `AddFriendReq(发起人 uid, token)`                   |
| `SureFriendReq(requester, token)`          | 查待处理请求对并比对 token；`change_friend` 双向加好友；入队 `ReqSureFriend`；成功后删除 pending 记录                                 | 给请求发起人推 `SureFriendReq(接受者 uid)`                           |
| `InviteGroupReq(invitee, gid)`             | 群存在；邀请人是群成员；被邀请人不在群；按 `(gid, invitee)` 复用/生成 token；入队 `ReqInviteGroup`                                    | 给 `invitee` 推 `InviteGroupReq(邀请人 uid, GroupRef, token)`      |
| `SureGroupReq(gid, token)`                 | 查 `(gid, uid)` 的 token 并比对；`add_unit(gid, uid)`；入队 `ReqSureGroup(uid, gid)`；删除 token                                    | 通过 `group_send` 给群内所有成员推 `SureGroupReq(新成员 uid, gid)` |
| `RemoveUnitFromGroup(target, gid)`         | 目标不能是自己；操作者不能是普通成员；操作者权限必须严格高于目标；`remove_unit_from_group`；入队 `ReqRemoveUnitFromGroup`             | 推给群成员和被移除者，客户端更新群/成员状态                            |
| `SetGroupUnitPermission(gid, target, per)` | 操作者和目标都在群内；目标不是群主；操作者不是普通成员；修改权限；入队 `ReqUpdateGroup(gid, 成员列表, Some(GroupHeader))`               | 给所有群成员推 `UpdateGroup`                                         |
| `DisbandGroup(gid)`                        | 操作者必须是群主；入队 `ReqUpdateGroup(gid, 成员列表, None)`；从 `UserManagement` 删除群                                              | 给成员推 `UpdateGroup(gid, None)`                                    |
| `RemoveSelfFromGroup(gid)`                 | 群主不能直接退群（需解散）；普通成员/管理员移出自己；入队 `ReqRemoveUnitFromGroup(uid, gid, uid)`                                       | 群成员和本人收到移除推送                                               |
| `RemoveFriend(target)`                     | `change_friend(uid, target, false)` 双向删除；入队 `ReqRemoveFriend(uid, target)`                                                     | 给 target 推 `RemoveFriend(uid)`                                     |
| `IntoGroupReq(gid)`                        | 查 `get_group_ref(gid)`；入队 `ReqIntoGroupReq(uid, GroupRef)`                                                                        | 把 `IntoGroupReq(申请人 uid, GroupRef)` 推给群主                     |
| `SureIntoGroupReq(target, gid)`            | 要求当前连接用户在 `gid` 里权限为 `All`（群主）；`add_unit(gid, target)`；入队 `ReqUpdateGroup(gid, 成员列表, Some(GroupHeader))` | 给所有群成员推 `UpdateGroup`                                         |

> 注：`GetServerState\n` 这个调试命令不经过 `NReq` 解析，它走的是 `handling_request` 的特殊分支。

---

## 8. 断开清理时序

```mermaid
sequenceDiagram
    autonumber
    participant RT as req_thread
    participant CH as CIMessage 通道
    participant MS as OnlinePool.message_stream
    participant CB as ConnectBall / push 线程

    RT->>RT: receive 返回 "OVER"（或解析失败）
    RT->>CH: send(CIMessage::Close(uid))
    MS->>CH: try_recv → Close(uid)
    MS->>CB: send(Push(SystemReq(Close)))
    MS->>MS: willremove = true
    CB->>MS: send(Push(SystemReq(ACK(uid))))
    MS->>MS: 若 willremove，pool.remove(uid)
```

**解释**：断开清理分两段，并且中间多了一次 ACK。

1. `req_thread` 读到 EOF 时 `receive()` 返回 `"OVER"`（解析失败也会导致线程退出）。线程返回后，外层闭包向 `OnlinePool` 的通道发送 `CIMessage::Close(uid)`。
2. `message_stream` 从通道里收到 `Close(uid)`：它先不删除用户，而是向该用户的 ConnectBall 发送 `Push(SystemReq(Close))`，并标记 `willremove = true`。
3. push 线程收到 `SystemReq(Close)` 后向 `OnlinePool` 回 `Push(SystemReq(ACK(uid)))`，然后退出。请求流在 `req_thread` 返回时已经释放，推送流在 push 线程退出时释放。
4. `message_stream` 收到 ACK，才真正 `pool.remove(uid)`，把 `ConnectBall` 从在线池删掉。

这样，“检测到断开”（`req_thread` 结束）和“释放注册信息”（`OnlinePool` 删除）被通道和 ACK 隔开了，不需要两个线程互相等待。`message_stream` 循环每 1ms 运行一次，因此清理会有毫秒级延迟。

---

## 9. 完整系统数据流（含群组）

业务请求经过同一条骨架：

```text
UI 操作 → NReq → req_thread（鉴权/改状态） → CIMessage::Req → message_stream → PushCIMessage → push 线程 → NPushStream → R3Client sync → 共享状态 + wake() → UI
```

查询请求会在 `req_thread` 里直接写回 `NReturnReq`；推送则会进入用户的私有通道，如果目标不在线就落到 `OfflineMessagePool`。

### 9.1 好友申请与接受

1. A 发送 `NReqSigle::AddFriendReq(B)`。
2. 服务端在 `invite_friend_token_map` 中查找 `(A, B)` 这对请求；不存在就生成 UUID token 并 `push` 进 `Vec<UserFriendReq>`，存在则复用旧 token；入队 `ReqAddFriend(A, B, token)`。
3. `message_stream` 给 B 推 `NPushStream::AddFriendReq(A, token)`（B 不在线则进离线池）。
4. B 的 `sync` 收到推送后，用 `get_user_ref(A)` 取到用户快照，把 `(A, token)` 放进请求队列；请求页显示好友申请卡片。
5. B 点“同意”：`SureFriendReq(A, token)`；服务端找到待处理对并校验 token，调用 `change_friend` 双向建立好友关系，入队 `ReqSureFriend` 并删除待处理记录；`message_stream` 给 A 推 `SureFriendReq(B)`。
6. B 的客户端在点击“同意”时已经本地加了好友；A 收到推送后本地加 B。
7. 点“拒绝”目前只在 B 的客户端移除请求，不会向服务端发请求。

### 9.2 群邀请与接受

1. A 发送 `InviteGroupReq(B, gid)`；服务端检查群存在、A 是群成员、B 不在群里，按 `(gid, B)` 复用/生成 token，入队 `ReqInviteGroup(A, B, GroupRef, token)`。
2. B 收到 `InviteGroupReq(A, GroupRef, token)`，请求页出现群邀请卡片。
3. B 同意：发送 `SureGroupReq(gid, token)`；服务端校验 token 后 `add_unit(gid, B)`、删除 token、入队 `ReqSureGroup(B, gid)`。
4. `message_stream` 通过 `group_send` 给群内**所有成员**推 `SureGroupReq(B, gid)`；客户端据此刷新 `GroupRef`、当前群的成员表，B 的客户端还会把这个群加入自己的群列表。
5. B 点“拒绝”：同样只在本地移除。

### 9.3 主动入群与审批

```mermaid
sequenceDiagram
    autonumber
    participant B as R3Client B（申请人）
    participant S as Server
    participant A as R3Client A（群主）
    participant M as 群成员

    B->>S: NReqSigle::IntoGroupReq(gid)
    S->>S: get_group_ref(gid)
    S->>A: Push(IntoGroupReq(B, GroupRef))
    Note over A: 请求页显示申请卡片
    A->>S: NReqSigle::SureIntoGroupReq(B, gid)
    S->>S: 校验 A 在群内权限为 All
    S->>S: add_unit(gid, B)
    S->>M: Push(UpdateGroup(gid, Some(GroupHeader)))
    S->>B: Push(UpdateGroup(gid, Some(GroupHeader)))
    Note over B: exist_group(gid) 为 false<br/>把群加入本地列表
```

- 申请人 B 在搜索页输入 GID 找到群，点击“请求入群”，发送 `IntoGroupReq(gid)`。
- 服务端查 `GroupRef` 后，把 `IntoGroupReq(B, GroupRef)` **只推给群主**（`group_ref.boss`）；普通管理员目前不会收到申请。
- 群主 A 在请求页点“同意”发送 `SureIntoGroupReq(B, gid)`；服务端校验连接用户 A 在群里是否为 `GroupPermission::All`，然后 `add_unit`、广播 `UpdateGroup(gid, Some(GroupHeader))` 给所有成员（含 B）。
- B 的客户端在 `UpdateGroup` 分支里先判断 `exist_group(gid)`：如果本地还没有这个群，就 `add_group`；所以审批通过后群会出现在 B 的群列表里。
- 群主点“拒绝”目前只在本地移除请求，服务端不保存待审批的入群申请。

---

## 10. 群组消息分发（fan-out）

```mermaid
sequenceDiagram
    autonumber
    participant A as R3Client A（发送方）
    participant RT as A 的 req_thread
    participant MS as OnlinePool.message_stream
    participant UM as UserManagement
    participant PT as 各成员 push 线程

    A->>RT: NReqSigle::Send(TargetAddress::Group(gid), msg)
    RT->>RT: 校验成员身份并覆盖 sender
    RT->>MS: CIMessage::Req(ReqCIMessage::Send(A, Group(gid), msg))
    MS->>UM: get_group_member(gid)
    UM-->>MS: [A, B, C, ...]

    loop 每个成员
        MS->>MS: send_push_msg(成员, Push(Send(Group(gid, A), msg)))
        MS->>PT: 目标在线则投递，离线则进离线池
    end
    PT-->>A: NPushStream::Send(Group(gid, A), msg)（回显）
    PT-->>B: NPushStream::Send(Group(gid, A), msg)
    PT-->>C: ...
```

**解释**：

- 群消息比私聊多一步：`message_stream` 调用 `UserManagement::get_group_member(gid)` 取得成员 UID 列表，然后对每个成员调用 `send_push_msg`。
- 在线成员通过 `ConnectBall.send` 进入自己的推送通道；离线成员的消息存到 `OfflineMessagePool`，下次上线由 `add_instance` 补发。
- **群聊发送方会收到自己的回显**：成员列表包含发送方，R3Client 在发群消息时**不往本地记录预插**，等服务端推回来后由 `sync` 归档并显示。
- **私聊不经过服务端回显**：`ReqCIMessage::Send` 对 `TargetAddress::User` 只推给目标用户；R3Client 在 `ActionR3::Send` 里先 `push_message` 本地记录，所以发送方自己看到消息。这是私聊和群聊目前在客户端侧的一个行为差异。
- `OnlinePool::message_stream` 按顺序从通道取事件；对每个用户，推送通过其私有通道交给 push 线程写回 TCP。服务端重启后离线池丢失，客户端聊天记录也只在内存里。

---

## 11. 客户端 R3Client

R3Client 是当前唯一的客户端，使用 CPUI 0.5.0 编写。

| 文件                | 职责                                                                         |
| ------------------- | ---------------------------------------------------------------------------- |
| `main.rs`         | 应用入口；在 `Login` / `Main` 两个视图间切换；读取命令行传入的服务端地址 |
| `login_view.rs`   | 注册/登录界面、`ConversionBoost` / `ConversionSendStream` 握手、失败重试 |
| `alert.rs`        | 通用提示对话框和登录应答解析                                                 |
| `main_view.rs`    | 主界面骨架、侧栏、`sync` 推送线程、`ActionR3` 分发                       |
| `tool.rs`         | 公共 UI 组件（卡片、气泡、头像）、`ActionR3`、本地会话记录、头像配色       |
| `chat_view.rs`    | 私聊页面                                                                     |
| `group_view.rs`   | 群组页面：群聊、建群、邀请、群信息与成员权限                                 |
| `search_view.rs`  | 用户/群组搜索页                                                              |
| `request_view.rs` | 统一请求页：好友申请、群邀请、入群申请卡片                                   |

**界面结构**：

- `Login`：UID/密码登录，可切换到注册；成功后持有请求流、推送流和 token，通过 `conversion_boost` / `conversion_boost_push` 完成握手。事务/推送连接失败分别弹 `RequestConnectFail` / `PushConnectFail`，重试成功后继续原来的流程。
- `Main`：左侧固定侧栏（聊天 / 群组 / 搜索 / 请求 + 当前用户头像）；右侧为当前子页面。每个页面只负责渲染和返回 `ActionR3`，真正的请求发送集中在 `Main::action_exec`。
- `sync` 线程：`Main::new` 后第一次 `ui()` 时启动，读取推送 TCP。它处理 `Send`、`AddFriendReq`、`SureFriendReq`、`InviteGroupReq`、`SureGroupReq`、`UpdateGroup`、`RemoveUnitFromGroup`、`IntoGroupReq`、`RemoveFriend`，更新共享状态后调用 `ui.waker().wake()` 让界面重绘。
- 共享状态用 `Arc<Mutex<...>>` 传给 sync 线程和各个视图：`UserInfo`、`RecordManagement`、`RequestWaitList`、当前聊天/群对象、群成员表、滚动到底标记等。

**请求页**把三种异步流程统一成一个 `Vec<RequestType>`：

```rust
pub enum RequestType {
    Friend(UserRef, String),
    Group(GroupRef, UserRef, String),
    IntoGroup(GroupRef, UserRef),
}
```

`RequestWaitList` 用自定义的 `PartialEq` 去重/删除（好友和群邀请比较时忽略 token，群邀请还允许用空 `user_ref` 匹配）。三张卡片分别对应同意/拒绝动作，`Main::action_exec` 再转换成 `SureFriendReq`、`SureGroupReq` 或 `SureIntoGroupReq`。

**界面细节**：

- 头像背景来自 `Main.profile_color` 的 6 个低饱和色：`#ffb7b2`、`#ffdac1`、`#e2f0cb`、`#b5ead7`、`#c7ceea`、`#f8f9fa`。取色公式是 `(名字长度 + 首字节 + uid) % 6`（群组用 GID），所以同一个人在不同列表里颜色稳定，不需要额外存状态。
- 自己的消息气泡用 `theme.accent_hover` 作背景、`theme.accent_foreground` 作文字；对方气泡用 `theme.muted` 和 `theme.muted_foreground`，跟随 CPUI 的浅色/深色主题。
- 每个子页面都有空状态（没有好友、没有群、没有请求、选中好友/群）和失败/成功 toast。

---

## 12. 安全模型：身份、权限与 token

当前实现的原则是：**身份来自连接，权限来自服务端数据，邀请/申请需要 token**。

**身份**

- 服务端以每条已登录 TCP 连接上的 `uid`（`ConnectInstance.uid`）为准，不信任请求体里自报的身份。
- `Send` 在入队前会用 `usm.find_user_ref(uid)` 覆盖 `ChatMessage.sender`；群聊分支还会用 `get_unit(gid, uid)` 同时校验成员身份并取群内成员快照。客户端修改 `sender.name` 不能冒充别人。

**群权限**

- 群操作都在服务端检查：发群消息需要是群成员；邀请需要邀请人在群内且被邀请人不在群内；踢人要求操作者不是普通成员且权限严格高于目标；设置权限要求目标不是群主、操作者不是普通成员；解散只能是群主；普通成员/管理员可自行退群，群主必须解散。
- `SureIntoGroupReq(申请人, gid)` 只允许当前连接用户在群内权限为 `All` 时执行，也就是由群主审批。
- `GroupPermission` 的 `Chat < Administrator < All` 顺序被用于比较成员权限高低。

**token 生命周期**

- **群邀请**：`invite_group_token_map: HashMap<(GroupId, UserId), String>`。重复邀请同一个人会复用已有 token；被邀请人调用 `SureGroupReq(gid, token)` 且校验通过后，`add_unit` 并把该条目删除。
- **好友请求**：`invite_friend_token_map: Vec<UserFriendReq>`，其中 `UserFriendReq { a, b, token }` 的相等比较忽略 token 和方向。重复请求复用 token；接受时校验“存在待处理请求 + token 一致”，成功后 `change_friend` 并删除记录。
- token 由 `uuid` 生成，只在被邀请人/被请求人的推送里下发，不进入群聊或公共列表。

**仍需注意**（详见下一节）：token 目前只在“接受”时删除；好友/群邀请的“拒绝”只在客户端本地移除，服务端记录/ token 仍在；主动入群也没有服务端待审批表。服务端还保留着未加保护的 `GetServerState` 调试入口。

---

## 13. 已知限制与后续计划

**已知限制**

- **无持久化**：用户、好友、群、离线消息、待处理 token 全部在内存中，服务端重启即清空；客户端的聊天记录也只在内存里。
- **明文密码**：密码在 `UserInfo` 中以明文保存，登录返回的 `UserInfo` 也带着密码，连接没有 TLS。仅建议在本地或可信局域网中测试。
- **没有自动化测试**：目前主要靠手工验证（通常会开两个 R3Client 窗口、用两个账号互测）。
- **拒绝语义不完整**：好友/群邀请的拒绝仅在客户端移除；主动入群的审批也没有服务端待处理记录。
- **请求流共享**：R3Client 的 `sync` 线程拿到 `req.try_clone()`，会用同一个请求 TCP 做 `get_user_ref` / `get_group_ref` / `get_group_member` 查询；UI 线程也在用这条流。小流量下没问题，并发时存在响应错配的可能，后续应把同步请求收口到单一请求线程。
- **启动连接没有重试**：客户端启动时会直接 `TcpStream::connect(&address).unwrap()`，服务端未启动时会 panic；登录后的连接重试是另一条路径。
- **调试接口**：服务端在握手阶段对任何新连接都响应字面量 `GetServerState\n`，会返回用户/在线/观察者快照；暴露环境应移除或加保护。
- 旧的 iced 客户端已移除；如需查看，切换到 `R4.0` 标签或对应历史提交。

**后续方向（可能）**

- 服务端持久化（用户、好友、群、离线消息、token）。
- 补自动化测试与 CI：优先覆盖权限校验、token 生命周期、协议序列化。
- R3Client 请求收口与连接生命周期整理（初始连接重试、断线重连）。
- 安全加固：密码哈希、TLS、服务端待审批记录、拒绝请求的服务端处理、移除或保护调试接口。
