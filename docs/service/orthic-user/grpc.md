# orthic-user gRPC API Reference

## Overview

orthic-user 提供 gRPC API 用于服务间通信，适合内部微服务调用场景。

**Endpoint**: `localhost:3001`
**Package**: `orthic.user.v1`
**Proto 文件**: `crates/orthic-user/proto/user.proto`

---

## 服务定义

```protobuf
service UserService {
  // 认证
  rpc Login(LoginRequest) returns (LoginResponse);
  rpc Logout(LogoutRequest) returns (LogoutResponse);
  rpc RefreshToken(RefreshTokenRequest) returns (RefreshTokenResponse);

  // MFA
  rpc VerifyMfa(VerifyMfaRequest) returns (VerifyMfaResponse);
  rpc EnableMfa(EnableMfaRequest) returns (EnableMfaResponse);
  rpc DisableMfa(DisableMfaRequest) returns (DisableMfaResponse);

  // 密码重置
  rpc RequestPasswordReset(RequestPasswordResetRequest) returns (RequestPasswordResetResponse);
  rpc ConfirmPasswordReset(ConfirmPasswordResetRequest) returns (ConfirmPasswordResetResponse);

  // 用户资料
  rpc GetProfile(GetProfileRequest) returns (GetProfileResponse);
  rpc UpdateProfile(UpdateProfileRequest) returns (UpdateProfileResponse);
  rpc ChangePassword(ChangePasswordRequest) returns (ChangePasswordResponse);

  // 会话管理
  rpc ListSessions(ListSessionsRequest) returns (ListSessionsResponse);
  rpc RevokeSession(RevokeSessionRequest) returns (RevokeSessionResponse);

  // 用户管理 (管理员)
  rpc GetUser(GetUserRequest) returns (GetUserResponse);
  rpc ListUsers(ListUsersRequest) returns (ListUsersResponse);
  rpc CreateUser(CreateUserRequest) returns (CreateUserResponse);
  rpc UpdateUser(UpdateUserRequest) returns (UpdateUserResponse);
  rpc DeleteUser(DeleteUserRequest) returns (DeleteUserResponse);
}
```

---

## 公共类型

### TokenPair

令牌对，包含访问令牌和刷新令牌。

```protobuf
message TokenPair {
  string access_token = 1;           // JWT 访问令牌
  int64 access_token_expires_at = 2; // 访问令牌过期时间 (Unix timestamp)
  string refresh_token = 3;          // 刷新令牌
  int64 refresh_token_expires_at = 4;// 刷新令牌过期时间 (Unix timestamp)
}
```

### UserInfo

用户信息。

```protobuf
message UserInfo {
  string id = 1;                     // 用户 ID (usr_xxx)
  string email = 2;                  // 邮箱
  bool email_verified = 3;           // 邮箱是否已验证
  optional string display_name = 4;  // 显示名称
  optional string avatar_url = 5;    // 头像 URL
  optional string phone = 6;         // 手机号 (E.164 格式)
  bool phone_verified = 7;           // 手机是否已验证
  bool mfa_enabled = 8;              // 是否启用 MFA
  string locale = 9;                 // 语言偏好 (如 zh-CN)
  string status = 10;                // 状态: pending, active, suspended, locked
  int64 created_at = 11;             // 创建时间 (Unix timestamp)
  int64 updated_at = 12;             // 更新时间 (Unix timestamp)
}
```

### SessionInfo

会话信息。

```protobuf
message SessionInfo {
  string id = 1;                     // 会话 ID (sess_xxx)
  string auth_method = 2;            // 认证方式: password, sso, phone, social
  optional string ip_address = 3;    // 客户端 IP
  optional string user_agent = 4;    // User-Agent
  bool is_current = 5;               // 是否为当前会话
  int64 created_at = 6;              // 创建时间
  int64 last_active_at = 7;          // 最后活跃时间
  int64 expires_at = 8;              // 过期时间
}
```

---

## 认证 RPC

### Login

用户登录。

**请求**:
```protobuf
message LoginRequest {
  string email = 1;                  // 用户邮箱
  string password = 2;               // 用户密码
  optional string ip_address = 3;    // 客户端 IP (用于审计)
  optional string user_agent = 4;    // User-Agent (用于会话标识)
}
```

**响应**:
```protobuf
message LoginResponse {
  oneof result {
    LoginSuccess success = 1;        // 登录成功
    MfaRequired mfa_required = 2;    // 需要 MFA 验证
  }
}

message LoginSuccess {
  TokenPair tokens = 1;              // 令牌对
  UserInfo user = 2;                 // 用户信息
}

message MfaRequired {
  string mfa_token = 1;              // 临时 MFA 令牌
  repeated string available_methods = 2; // 可用的 MFA 方式
}
```

**示例** (Go):
```go
client := userv1.NewUserServiceClient(conn)

resp, err := client.Login(ctx, &userv1.LoginRequest{
    Email:     "user@example.com",
    Password:  "SecureP@ssw0rd!",
    IpAddress: proto.String("192.168.1.100"),
    UserAgent: proto.String("MyApp/1.0"),
})

switch r := resp.Result.(type) {
case *userv1.LoginResponse_Success:
    fmt.Printf("Token: %s\n", r.Success.Tokens.AccessToken)
case *userv1.LoginResponse_MfaRequired:
    fmt.Printf("MFA required, token: %s\n", r.MfaRequired.MfaToken)
}
```

**gRPC 状态码**:
| 状态码 | 说明 |
|--------|------|
| UNAUTHENTICATED | 邮箱或密码错误 |
| PERMISSION_DENIED | 账号已锁定或暂停 |
| INVALID_ARGUMENT | 请求参数无效 |

---

### Logout

用户登出。

**请求**:
```protobuf
message LogoutRequest {
  string session_id = 1;             // 会话 ID
  bool revoke_all = 2;               // 是否撤销所有会话
}
```

**响应**:
```protobuf
message LogoutResponse {
  bool success = 1;                  // 是否成功
}
```

---

### RefreshToken

刷新访问令牌。

**请求**:
```protobuf
message RefreshTokenRequest {
  string refresh_token = 1;          // 刷新令牌
}
```

**响应**:
```protobuf
message RefreshTokenResponse {
  TokenPair tokens = 1;              // 新的令牌对
}
```

**gRPC 状态码**:
| 状态码 | 说明 |
|--------|------|
| UNAUTHENTICATED | 刷新令牌无效或已过期 |
| ABORTED | 检测到令牌重用（可能被盗） |

---

## MFA RPC

### VerifyMfa

验证 MFA 代码。

**请求**:
```protobuf
message VerifyMfaRequest {
  string mfa_token = 1;              // Login 返回的临时 MFA 令牌
  string code = 2;                   // 6 位 TOTP 验证码
}
```

**响应**:
```protobuf
message VerifyMfaResponse {
  TokenPair tokens = 1;              // 令牌对
  UserInfo user = 2;                 // 用户信息
}
```

**gRPC 状态码**:
| 状态码 | 说明 |
|--------|------|
| INVALID_ARGUMENT | MFA 验证码错误 |
| DEADLINE_EXCEEDED | MFA 令牌已过期 |

---

### EnableMfa

启用 MFA。

**请求**:
```protobuf
message EnableMfaRequest {
  string user_id = 1;                // 用户 ID
}
```

**响应**:
```protobuf
message EnableMfaResponse {
  string secret = 1;                 // TOTP 密钥 (Base32)
  string qr_code_url = 2;            // otpauth:// URL (用于生成二维码)
  repeated string recovery_codes = 3;// 10 个恢复码
}
```

---

### DisableMfa

禁用 MFA。

**请求**:
```protobuf
message DisableMfaRequest {
  string user_id = 1;                // 用户 ID
  string password = 2;               // 当前密码 (验证身份)
}
```

**响应**:
```protobuf
message DisableMfaResponse {
  bool success = 1;
}
```

---

## 密码重置 RPC

### RequestPasswordReset

请求密码重置。

**请求**:
```protobuf
message RequestPasswordResetRequest {
  string email = 1;                  // 用户邮箱
}
```

**响应**:
```protobuf
message RequestPasswordResetResponse {
  bool success = 1;                  // 总是返回 true (防枚举)
  string message = 2;                // 提示信息
}
```

---

### ConfirmPasswordReset

确认密码重置。

**请求**:
```protobuf
message ConfirmPasswordResetRequest {
  string token = 1;                  // 重置令牌 (来自邮件)
  string new_password = 2;           // 新密码
}
```

**响应**:
```protobuf
message ConfirmPasswordResetResponse {
  bool success = 1;
}
```

**gRPC 状态码**:
| 状态码 | 说明 |
|--------|------|
| INVALID_ARGUMENT | 令牌无效或新密码不符合要求 |
| NOT_FOUND | 重置令牌不存在 |
| DEADLINE_EXCEEDED | 重置令牌已过期 |

---

## 用户资料 RPC

### GetProfile

获取用户资料。

**请求**:
```protobuf
message GetProfileRequest {
  string user_id = 1;                // 用户 ID
}
```

**响应**:
```protobuf
message GetProfileResponse {
  UserInfo user = 1;                 // 用户信息
}
```

---

### UpdateProfile

更新用户资料。

**请求**:
```protobuf
message UpdateProfileRequest {
  string user_id = 1;                // 用户 ID
  optional string display_name = 2;  // 显示名称
  optional string avatar_url = 3;    // 头像 URL
  optional string locale = 4;        // 语言偏好
}
```

**响应**:
```protobuf
message UpdateProfileResponse {
  UserInfo user = 1;                 // 更新后的用户信息
}
```

---

### ChangePassword

修改密码。

**请求**:
```protobuf
message ChangePasswordRequest {
  string user_id = 1;                // 用户 ID
  string current_password = 2;       // 当前密码
  string new_password = 3;           // 新密码
}
```

**响应**:
```protobuf
message ChangePasswordResponse {
  bool success = 1;
}
```

**gRPC 状态码**:
| 状态码 | 说明 |
|--------|------|
| UNAUTHENTICATED | 当前密码错误 |
| INVALID_ARGUMENT | 新密码不符合要求 |

---

## 会话管理 RPC

### ListSessions

列出用户会话。

**请求**:
```protobuf
message ListSessionsRequest {
  string user_id = 1;                // 用户 ID
  optional string current_session_id = 2; // 当前会话 ID (用于标记)
}
```

**响应**:
```protobuf
message ListSessionsResponse {
  repeated SessionInfo sessions = 1; // 会话列表
}
```

---

### RevokeSession

撤销会话。

**请求**:
```protobuf
message RevokeSessionRequest {
  string user_id = 1;                // 用户 ID
  string session_id = 2;             // 要撤销的会话 ID
}
```

**响应**:
```protobuf
message RevokeSessionResponse {
  bool success = 1;
}
```

**gRPC 状态码**:
| 状态码 | 说明 |
|--------|------|
| NOT_FOUND | 会话不存在 |
| PERMISSION_DENIED | 无权撤销此会话 |

---

## 用户管理 RPC (管理员)

### GetUser

获取用户信息。

**请求**:
```protobuf
message GetUserRequest {
  string user_id = 1;                // 用户 ID
}
```

**响应**:
```protobuf
message GetUserResponse {
  UserInfo user = 1;                 // 用户信息
}
```

---

### ListUsers

列出用户。

**请求**:
```protobuf
message ListUsersRequest {
  int32 page = 1;                    // 页码 (从 1 开始)
  int32 page_size = 2;               // 每页数量
  optional string status = 3;        // 按状态过滤
  optional string search = 4;        // 搜索关键词 (邮箱/名称)
}
```

**响应**:
```protobuf
message ListUsersResponse {
  repeated UserInfo users = 1;       // 用户列表
  int32 total = 2;                   // 总数
  int32 page = 3;                    // 当前页码
  int32 page_size = 4;               // 每页数量
}
```

---

### CreateUser

创建用户 (管理员)。

**请求**:
```protobuf
message CreateUserRequest {
  string email = 1;                  // 邮箱
  string password = 2;               // 密码
  optional string display_name = 3;  // 显示名称
  optional string locale = 4;        // 语言偏好
}
```

**响应**:
```protobuf
message CreateUserResponse {
  UserInfo user = 1;                 // 创建的用户信息
}
```

**gRPC 状态码**:
| 状态码 | 说明 |
|--------|------|
| ALREADY_EXISTS | 邮箱已注册 |
| INVALID_ARGUMENT | 参数无效 |

---

### UpdateUser

更新用户 (管理员)。

**请求**:
```protobuf
message UpdateUserRequest {
  string user_id = 1;                // 用户 ID
  optional string display_name = 2;  // 显示名称
  optional string avatar_url = 3;    // 头像 URL
  optional string locale = 4;        // 语言偏好
  optional string status = 5;        // 状态: active, suspended
}
```

**响应**:
```protobuf
message UpdateUserResponse {
  UserInfo user = 1;                 // 更新后的用户信息
}
```

---

### DeleteUser

删除用户 (管理员)。

**请求**:
```protobuf
message DeleteUserRequest {
  string user_id = 1;                // 用户 ID
}
```

**响应**:
```protobuf
message DeleteUserResponse {
  bool success = 1;
}
```

---

## 错误处理

gRPC 使用标准状态码，错误详情通过 metadata 传递。

### 状态码映射

| gRPC 状态码 | HTTP 状态码 | 说明 |
|-------------|-------------|------|
| OK | 200 | 成功 |
| INVALID_ARGUMENT | 400 | 请求参数无效 |
| UNAUTHENTICATED | 401 | 未认证或认证失败 |
| PERMISSION_DENIED | 403 | 权限不足 |
| NOT_FOUND | 404 | 资源不存在 |
| ALREADY_EXISTS | 409 | 资源已存在 |
| ABORTED | 409 | 操作被中止 (如令牌重用) |
| DEADLINE_EXCEEDED | 408 | 超时 (如令牌过期) |
| INTERNAL | 500 | 内部错误 |
| UNAVAILABLE | 503 | 服务不可用 |

### 错误详情

错误详情通过 `grpc-status-details-bin` metadata 传递：

```go
st, ok := status.FromError(err)
if ok {
    for _, detail := range st.Details() {
        switch t := detail.(type) {
        case *errdetails.BadRequest:
            // 字段验证错误
            for _, v := range t.FieldViolations {
                fmt.Printf("Field: %s, Error: %s\n", v.Field, v.Description)
            }
        case *errdetails.ErrorInfo:
            // 业务错误信息
            fmt.Printf("Reason: %s, Domain: %s\n", t.Reason, t.Domain)
            fmt.Printf("Metadata: %v\n", t.Metadata)
        }
    }
}
```

### 错误码 (ErrorInfo.Reason)

错误码格式为 7 位数字：`MMM_EEEE`（模块标识符 + 模块内错误码）

**认证错误 (402_xxxx)**:
| 错误码 | Reason | 说明 |
|--------|--------|------|
| 4020001 | AUTH_INVALID_CREDENTIALS | 邮箱或密码错误 |
| 4020002 | AUTH_TOKEN_EXPIRED | Token 已过期 |
| 4020003 | AUTH_TOKEN_INVALID | Token 无效 |
| 4020004 | AUTH_TOKEN_REVOKED | Token 已撤销 |
| 4020005 | AUTH_SESSION_NOT_FOUND | 会话不存在 |
| 4020008 | AUTH_MFA_INVALID_CODE | MFA 验证码错误 |
| 4020015 | AUTH_ACCOUNT_LOCKED | 账号已锁定 |
| 4020016 | AUTH_REFRESH_TOKEN_REUSED | 检测到令牌重用 |
| 4020018 | AUTH_ACCOUNT_SUSPENDED | 账号已暂停 |

**用户错误 (401_xxxx)**:
| 错误码 | Reason | 说明 |
|--------|--------|------|
| 4010001 | USER_NOT_FOUND | 用户不存在 |
| 4010002 | USER_ALREADY_EXISTS | 用户已存在 |

**权限错误 (403_xxxx)**:
| 错误码 | Reason | 说明 |
|--------|--------|------|
| 4030001 | RBAC_PERMISSION_DENIED | 权限不足 |

---

## 认证

gRPC 调用需要在 metadata 中传递认证信息。

### Bearer Token

```go
md := metadata.New(map[string]string{
    "authorization": "Bearer " + accessToken,
})
ctx := metadata.NewOutgoingContext(ctx, md)

resp, err := client.GetProfile(ctx, &userv1.GetProfileRequest{
    UserId: "usr_xxx",
})
```

### 服务间认证

服务间调用可使用 mTLS 或服务账号令牌：

```go
// mTLS
creds, _ := credentials.NewClientTLSFromFile("ca.crt", "user.orthic.local")
conn, _ := grpc.Dial("user.orthic.local:3001", grpc.WithTransportCredentials(creds))

// 服务账号
md := metadata.New(map[string]string{
    "x-service-name": "airlock-gateway",
    "x-service-token": serviceToken,
})
```

---

## 客户端示例

### Go

```go
package main

import (
    "context"
    "log"

    "google.golang.org/grpc"
    "google.golang.org/grpc/credentials/insecure"
    userv1 "github.com/orthic/orthic/gen/go/user/v1"
)

func main() {
    // 连接
    conn, err := grpc.Dial("localhost:3001", grpc.WithTransportCredentials(insecure.NewCredentials()))
    if err != nil {
        log.Fatal(err)
    }
    defer conn.Close()

    client := userv1.NewUserServiceClient(conn)

    // 登录
    resp, err := client.Login(context.Background(), &userv1.LoginRequest{
        Email:    "user@example.com",
        Password: "password123",
    })
    if err != nil {
        log.Fatal(err)
    }

    switch r := resp.Result.(type) {
    case *userv1.LoginResponse_Success:
        log.Printf("Login success, user: %s", r.Success.User.Email)
    case *userv1.LoginResponse_MfaRequired:
        log.Printf("MFA required")
    }
}
```

### Rust (tonic)

```rust
use tonic::Request;
use user::user_service_client::UserServiceClient;
use user::{LoginRequest, login_response::Result as LoginResult};

mod user {
    tonic::include_proto!("orthic.user.v1");
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = UserServiceClient::connect("http://localhost:3001").await?;

    let request = Request::new(LoginRequest {
        email: "user@example.com".into(),
        password: "password123".into(),
        ip_address: None,
        user_agent: None,
    });

    let response = client.login(request).await?;

    match response.into_inner().result {
        Some(LoginResult::Success(s)) => {
            println!("Token: {}", s.tokens.unwrap().access_token);
        }
        Some(LoginResult::MfaRequired(m)) => {
            println!("MFA token: {}", m.mfa_token);
        }
        None => println!("No result"),
    }

    Ok(())
}
```

### Python (grpcio)

```python
import grpc
import user_pb2
import user_pb2_grpc

def main():
    channel = grpc.insecure_channel('localhost:3001')
    stub = user_pb2_grpc.UserServiceStub(channel)

    # 登录
    response = stub.Login(user_pb2.LoginRequest(
        email="user@example.com",
        password="password123"
    ))

    if response.HasField('success'):
        print(f"Token: {response.success.tokens.access_token}")
    elif response.HasField('mfa_required'):
        print(f"MFA required: {response.mfa_required.mfa_token}")

if __name__ == '__main__':
    main()
```

---

## 健康检查

支持 gRPC 健康检查协议 (grpc.health.v1)：

```bash
grpcurl -plaintext localhost:3001 grpc.health.v1.Health/Check
```

```json
{
  "status": "SERVING"
}
```

---

## 反射

开发环境启用 gRPC 反射：

```bash
# 列出服务
grpcurl -plaintext localhost:3001 list

# 描述服务
grpcurl -plaintext localhost:3001 describe orthic.user.v1.UserService

# 调用方法
grpcurl -plaintext -d '{"email":"user@example.com","password":"pass"}' \
  localhost:3001 orthic.user.v1.UserService/Login
```
