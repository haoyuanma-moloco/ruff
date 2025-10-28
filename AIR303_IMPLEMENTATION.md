# AIR303 Implementation Summary

## Overview
Added a new Ruff rule `AIR303` to detect and fix breaking changes in the Kubernetes provider upgrade from 8.2 to 10.8 in Airflow.

## Breaking Changes Addressed

### 1. Module Rename
- **Old**: `airflow.providers.cncf.kubernetes.operators.kubernetes_pod`
- **New**: `airflow.providers.cncf.kubernetes.operators.pod`

### 2. Parameter Rename
- **Old**: `is_delete_operator_pod` (bool)
- **New**: `on_finish_action` (string)
- **Mapping**:
  - `is_delete_operator_pod=True` → `on_finish_action="delete"`
  - `is_delete_operator_pod=False` → `on_finish_action="keep"`

## Files Created/Modified

### Created Files
1. `crates/ruff_linter/src/rules/airflow/rules/kubernetes_provider_changes.rs`
   - Main rule implementation
   - Detects deprecated module imports
   - Detects `is_delete_operator_pod` parameter usage
   - Provides auto-fix for clear cases (literal boolean values)

2. `crates/ruff_linter/resources/test/fixtures/airflow/AIR303_kubernetes_provider.py`
   - Test cases for the new rule

### Modified Files
1. `crates/ruff_linter/src/rules/airflow/rules/mod.rs`
   - Added export for `kubernetes_provider_changes` module
   - Added test case for AIR303

2. `crates/ruff_linter/src/codes.rs`
   - Registered AIR303 rule in the code mapping

3. `crates/ruff_linter/src/checkers/ast/analyze/expression.rs`
   - Added checker calls for expression nodes:
     - Name expressions
     - Attribute expressions
     - Call expressions

4. `crates/ruff_linter/src/checkers/ast/analyze/statement.rs`
   - Added checker call for function definitions to detect parameter usage

## Implementation Details

### Detection Logic

#### Module Import Detection
The rule detects imports from the old module path:
```python
from airflow.providers.cncf.kubernetes.operators.kubernetes_pod import KubernetesPodOperator
```

And suggests:
```python
from airflow.providers.cncf.kubernetes.operators.pod import KubernetesPodOperator
```

#### Parameter Detection
The rule detects usage of `is_delete_operator_pod` parameter in `KubernetesPodOperator` calls:

```python
# Detects and fixes this:
KubernetesPodOperator(
    name="example",
    is_delete_operator_pod=True,
)

# To this:
KubernetesPodOperator(
    name="example",
    on_finish_action="delete",
)
```

### Auto-Fix Behavior

- **Literal boolean values**: Full auto-fix is provided
  - `is_delete_operator_pod=True` → `on_finish_action="delete"`
  - `is_delete_operator_pod=False` → `on_finish_action="keep"`

- **Variable values**: Warning only (no auto-fix)
  - Provides guidance on the correct mapping

### Test Cases

The test file (`AIR303_kubernetes_provider.py`) includes:
1. Basic module import detection
2. Parameter detection with `True` and `False` values
3. Parameter detection with variable values
4. Both old and new module import scenarios
5. Parameter usage in calls to `KubernetesPodOperator`

## Usage

The rule can be enabled in ruff configuration:

```toml
[tool.ruff.lint]
select = ["AIR"]  # Includes AIR303

# Or specifically:
select = ["AIR303"]
```

## Running Tests

Once the build succeeds, you can run the tests with:

```bash
# Run all Airflow tests including the new AIR303 tests
cargo test airflow

# Run specific test
cargo test --test airflow AIR303_kubernetes_provider
```

## Next Steps

To complete the implementation:
1. Build and verify there are no compilation errors
2. Run the tests to generate snapshots
3. Verify the diagnostics match expected behavior
4. Update documentation if needed

## Notes

- The rule follows the same patterns as existing Airflow rules (AIR301, AIR302, etc.)
- It uses the existing helper functions from `airflow::helpers`
- The fix availability is set to `FixAvailability::Sometimes` since fixes are only available for literal boolean values
