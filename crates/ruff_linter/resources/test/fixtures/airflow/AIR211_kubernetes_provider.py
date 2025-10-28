# Test cases for Kubernetes provider breaking changes (10.8 upgrade)

# Test import from legacy module
from airflow.providers.cncf.kubernetes.operators.kubernetes_pod import KubernetesPodOperator


task = KubernetesPodOperator(
    name="example",
    is_delete_operator_pod=True,
)

# Test legacy parameter usage
task_false = KubernetesPodOperator(
    name="example",
    is_delete_operator_pod=False,
)

# Test with variable
delete_pod = True
task_var = KubernetesPodOperator(
    name="example",
    is_delete_operator_pod=delete_pod,
)

# Test import from new module (should not trigger)
from airflow.providers.cncf.kubernetes.operators.pod import KubernetesPodOperator as PodOp

# Should still flag the parameter
task_new_module = PodOp(
    name="example",
    is_delete_operator_pod=True,
)

from moloco.operators.gke_pod import build_k8s_pod_operator


factory_task = build_k8s_pod_operator(
    name="factory_example",
    is_delete_operator_pod=True,
)
