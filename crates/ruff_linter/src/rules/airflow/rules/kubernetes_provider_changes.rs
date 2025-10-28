use crate::checkers::ast::Checker;
use crate::rules::airflow::helpers::{generate_import_edit, is_guarded_by_try_except};
use crate::{Edit, Fix, FixAvailability, Violation};
use ruff_macros::{ViolationMetadata, derive_message_formats};
use ruff_python_ast::{
    Arguments, Expr, ExprAttribute, ExprCall, ExprName, StmtFunctionDef, StmtImportFrom,
    name::QualifiedName,
};
use ruff_python_semantic::Modules;
use ruff_text_size::Ranged;
use ruff_text_size::TextRange;

/// ## What it does
/// Checks for uses of deprecated Kubernetes provider functions and parameters.
///
/// ## Why is this bad?
/// The Kubernetes provider upgrade from 8.2 to 10.8 introduced breaking changes:
/// - Module `airflow.providers.cncf.kubernetes.operators.kubernetes_pod` was renamed to `pod`
/// - Parameter `is_delete_operator_pod` was replaced with `on_finish_action`
///
/// ## Example
/// ```python
/// from airflow.providers.cncf.kubernetes.operators.kubernetes_pod import (
///     KubernetesPodOperator,
/// )
///
/// task = KubernetesPodOperator(
///     name="example",
///     is_delete_operator_pod=True,
/// )
/// ```
///
/// Use instead:
/// ```python
/// from airflow.providers.cncf.kubernetes.operators.pod import (
///     KubernetesPodOperator,
/// )
///
/// task = KubernetesPodOperator(
///     name="example",
///     on_finish_action="delete_pod",
/// )
/// ```
#[derive(ViolationMetadata)]
#[violation_metadata(stable_since = "0.13.0")]
pub(crate) struct KubernetesProviderBreakingChanges {
    deprecated: String,
    message: String,
}

impl Violation for KubernetesProviderBreakingChanges {
    const FIX_AVAILABILITY: FixAvailability = FixAvailability::Sometimes;

    #[derive_message_formats]
    fn message(&self) -> String {
        let KubernetesProviderBreakingChanges { deprecated, .. } = self;
        format!("`{deprecated}` is deprecated in Kubernetes provider 10.8")
    }

    fn fix_title(&self) -> Option<String> {
        let KubernetesProviderBreakingChanges { message, .. } = self;
        Some(message.clone())
    }
}

/// AIR303
pub(crate) fn kubernetes_provider_changes_expr(checker: &Checker, expr: &Expr) {
    if !checker.semantic().seen_module(Modules::AIRFLOW) {
        return;
    }

    match expr {
        Expr::Call(ExprCall {
            func, arguments, ..
        }) => {
            if let Some(qualified_name) = checker.semantic().resolve_qualified_name(func) {
                check_call_arguments(checker, &qualified_name, arguments);
            }
            check_is_delete_operator_pod_parameter(checker, func, arguments);
        }
        Expr::Attribute(ExprAttribute { attr, .. }) => {
            check_module_rename(checker, expr, attr.range());
        }
        Expr::Name(ExprName {
            range,
            ..
        }) => {
            check_module_rename(checker, expr, *range);
        }
        _ => {}
    }
}

/// Check if `is_delete_operator_pod` parameter is used and suggest replacement
fn check_is_delete_operator_pod_parameter(
    checker: &Checker,
    func: &Expr,
    arguments: &Arguments,
) {
    let Some(qualified_name) = checker.semantic().resolve_qualified_name(func) else {
        return;
    };

    // Check if this is KubernetesPodOperator from either the old or new module
    let is_kubernetes_pod_operator = matches!(
        qualified_name.segments(),
        [
            "airflow",
            "providers",
            "cncf",
            "kubernetes",
            "operators",
            "pod",
            "KubernetesPodOperator"
        ] | [
            "airflow",
            "providers",
            "cncf",
            "kubernetes",
            "operators",
            "kubernetes_pod",
            "KubernetesPodOperator"
        ]
    );

    // Also check for build_k8s_pod_operator or similar factory functions
    let is_factory_function = qualified_name.segments().last().map_or(false, |&name| {
        matches!(
            name,
            "build_k8s_pod_operator" | "create_k8s_pod_operator" | "get_k8s_pod_operator"
        )
    });

    // Only check the parameter for Kubernetes-related functions
    if !is_kubernetes_pod_operator && !is_factory_function {
        return;
    }

    // Find is_delete_operator_pod parameter
    let Some(keyword) = arguments.find_keyword("is_delete_operator_pod") else {
        return;
    };

    let range = keyword
        .arg
        .as_ref()
        .map_or_else(|| keyword.range(), Ranged::range);

    // Try to determine the boolean value to suggest the correct replacement
    let (replacement_value, can_auto_fix) = if let Some(expr) = keyword.value.as_literal_expr() {
        match expr {
            ruff_python_ast::LiteralExpressionRef::BooleanLiteral(boolean_literal) => {
                if boolean_literal.value {
                    ("delete_pod", true)
                } else {
                    ("keep_pod", true)
                }
            }
            _ => ("delete_pod", false),
        }
    } else {
        // If we can't determine the value (e.g., it's a variable),
        // suggest the common case (True -> delete_pod)
        ("delete_pod", false)
    };

    let mut diagnostic = checker.report_diagnostic(
        KubernetesProviderBreakingChanges {
            deprecated: "is_delete_operator_pod".to_string(),
            message: if can_auto_fix {
                format!("Use `on_finish_action=\"{replacement_value}\"` instead")
            } else {
                "Use `on_finish_action` with `\"delete_pod\"` (for True) or `\"keep_pod\"` (for False) instead".to_string()
            },
        },
        range,
    );

    // Generate fix only if we can determine the exact replacement
    if can_auto_fix {
        // Replace the entire keyword argument, not just the parameter name
        let keyword_range = keyword.range();
        diagnostic.set_fix(Fix::safe_edit(Edit::range_replacement(
            format!("on_finish_action=\"{replacement_value}\""),
            keyword_range,
        )));
    }
}

/// Check for module rename from kubernetes_pod to pod
fn check_module_rename(checker: &Checker, expr: &Expr, range: TextRange) {
    let semantic = checker.semantic();

    let Some(qualified_name) = semantic.resolve_qualified_name(expr) else {
        return;
    };

    // Check for the old module path
    let segments = qualified_name.segments();
    let replacement = match segments {
        [
            "airflow",
            "providers",
            "cncf",
            "kubernetes",
            "operators",
            "kubernetes_pod",
            name,
        ] => {
            let new_module = "airflow.providers.cncf.kubernetes.operators.pod";
            Some((new_module, *name))
        }
        _ => None,
    };

    let Some((module, name)) = replacement else {
        return;
    };

    if is_guarded_by_try_except(expr, module, name, checker.semantic()) {
        return;
    }

    let import_target = name.split('.').next().unwrap_or(name);
    let mut diagnostic = checker.report_diagnostic(
        KubernetesProviderBreakingChanges {
            deprecated: qualified_name.to_string(),
            message: format!("Use `{name}` from `{module}` instead"),
        },
        range,
    );

    if let Some(fix) = generate_import_edit(expr, checker, module, import_target, range) {
        diagnostic.set_fix(fix);
    }
}

/// Check call arguments for parameter deprecation
fn check_call_arguments(_checker: &Checker, _qualified_name: &QualifiedName, _arguments: &Arguments) {
    match _qualified_name.segments() {
        [
            "airflow",
            "providers",
            "cncf",
            "kubernetes",
            "operators",
            "kubernetes_pod",
            ..
        ] => {
            // This module is deprecated, it should be handled by check_module_rename
        }
        _ => {}
    }
}

/// Check if the function parameters for is_delete_operator_pod are used in function definitions
pub(crate) fn kubernetes_provider_changes_function_def(
    checker: &Checker,
    function_def: &StmtFunctionDef,
) {
    if !checker.semantic().seen_module(Modules::AIRFLOW) {
        return;
    }

    // Check for is_delete_operator_pod parameter
    for param in function_def.parameters.iter_non_variadic_params() {
        let param_name = param.name();
        if param_name.as_str() == "is_delete_operator_pod" {
            checker.report_diagnostic(
                KubernetesProviderBreakingChanges {
                    deprecated: param_name.to_string(),
                    message: "Use `on_finish_action` parameter instead (expects string, not bool)"
                        .to_string(),
                },
                param_name.range(),
            );
        }
    }
}

/// Check import statements for deprecated module imports
pub(crate) fn kubernetes_provider_changes_import_from(
    checker: &Checker,
    import_from: &StmtImportFrom,
) {
    if !checker.semantic().seen_module(Modules::AIRFLOW) {
        return;
    }

    let Some(module) = import_from.module.as_deref() else {
        return;
    };

    // Check if this is the deprecated kubernetes_pod module
    if module == "airflow.providers.cncf.kubernetes.operators.kubernetes_pod" {
        let replacement_module = "airflow.providers.cncf.kubernetes.operators.pod";
        
        for alias in &import_from.names {
            if alias.name.as_str() == "KubernetesPodOperator" {
                let mut diagnostic = checker.report_diagnostic(
                    KubernetesProviderBreakingChanges {
                        deprecated: format!("{module}.{}", alias.name.as_str()),
                        message: format!("Use `{}` from `{}` instead", alias.name.as_str(), replacement_module),
                    },
                    alias.range(),
                );

                // Generate a fix that replaces the entire import statement
                let new_module_str = replacement_module.replace("airflow.", "");
                let old_module_str = module.replace("airflow.", "");
                
                let existing_module_range = import_from.module.as_ref().map(|m| m.range()).unwrap_or_else(|| import_from.range());
                let module_content = checker.locator().slice(existing_module_range);
                let new_module_content = module_content.replace(&old_module_str, &new_module_str);
                
                diagnostic.set_fix(Fix::safe_edit(Edit::range_replacement(
                    new_module_content,
                    existing_module_range,
                )));
            }
        }
    }
}
