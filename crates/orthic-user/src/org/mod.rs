//! Organization management module.
//!
//! Provides organization CRUD, member management, invitations, and workspace features.

mod handlers;
mod service;

pub use handlers::{
    AcceptInvitationRequest, AcceptInvitationResponse, AddMemberRequest, AddMemberResponse,
    CreateInvitationRequest, CreateInvitationResponse, CreateOrganizationRequest,
    CreateOrganizationResponse, DeleteOrganizationRequest, DeleteOrganizationResponse,
    GetOrganizationRequest, GetOrganizationResponse, InvitationInfo, ListInvitationsRequest,
    ListInvitationsResponse, ListMembersRequest, ListMembersResponse, ListOrganizationsRequest,
    ListOrganizationsResponse, MemberInfo, OrganizationHandler, OrganizationInfo,
    RemoveMemberRequest, RemoveMemberResponse, RevokeInvitationRequest, RevokeInvitationResponse,
    SwitchOrganizationRequest, SwitchOrganizationResponse, UpdateMemberRoleRequest,
    UpdateMemberRoleResponse, UpdateOrganizationRequest, UpdateOrganizationResponse,
};
pub use service::{OrganizationService, OrganizationServiceConfig};
