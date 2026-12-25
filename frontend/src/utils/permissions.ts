/** 拆分权限码 `"{resource}:{action}"` 为资源段与动作段（无冒号时动作段为空串） */
function splitPermissionCode(code: string): { resource: string; action: string } {
  const sepIdx = code.indexOf(':');
  return sepIdx > 0
    ? { resource: code.slice(0, sepIdx), action: code.slice(sepIdx + 1) }
    : { resource: code, action: '' };
}

/** 动作等价匹配（后端 action 命名不统一：read/view 等价，update/edit 等价） */
function actionEquivalent(userAction: string, requiredAction: string): boolean {
  if (userAction === '*' || userAction === requiredAction) return true;
  if (
    (userAction === 'read' && requiredAction === 'view') ||
    (userAction === 'view' && requiredAction === 'read')
  )
    return true;
  if (
    (userAction === 'update' && requiredAction === 'edit') ||
    (userAction === 'edit' && requiredAction === 'update')
  )
    return true;
  return false;
}

/**
 * 详情/编辑（`/{id}`）可访问性判定——与后端 `matches_permission` 同源。
 * 登录与 `/auth/me` 只序列化 `"{resource}:{action}"`，不携带 resource_id；
 * 前端可见权限码均为角色级授权，覆盖该资源全部实例。
 */
export function canAccessDetailPermission(
  resourceType: string,
  action: string,
  userPermissions: readonly string[]
): boolean {
  return userPermissions.some(up => {
    const { resource, action: userAction } = splitPermissionCode(up);
    const resourceMatch = resource === resourceType || resource === '*' || resourceType === '*';
    if (!resourceMatch) return false;
    return actionEquivalent(userAction, action);
  });
}

/**
 * 路由与列表入口的权限码匹配：支持 `*:*`、`resource:*`、read/view 与 update/edit 等价。
 * 键一律按资源名精确匹配，不按粗域展开：持某域任一细资源键不得放行整域菜单，
 * 菜单可见性只由路由声明的细资源键与角色实际授权决定。
 */
export function hasRoutePermission(
  required: string | string[] | undefined,
  userPermissions: readonly string[]
): boolean {
  if (!required) return true;
  const requiredList = Array.isArray(required) ? required : [required];
  return requiredList.some(req => {
    const { resource: reqResource, action: reqAction } = splitPermissionCode(req);
    return userPermissions.some(up => {
      const { resource: upResource, action: upAction } = splitPermissionCode(up);
      if (upResource === '*' && upAction === '*') return true;
      if (upResource !== reqResource) return false;
      return actionEquivalent(upAction, reqAction);
    });
  });
}
