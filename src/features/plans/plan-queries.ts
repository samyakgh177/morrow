import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type ClosePlanDaySessionInput_Deserialize,
  type CreatePlanDayInput_Deserialize,
  type CreatePlanInput_Deserialize,
  type CreatePlanTaskInput_Deserialize,
  type CreatePlanTaskResourceInput_Deserialize,
  type JumpToPlanDayInput,
  type PlanFilter_Deserialize,
  type ReorderPlanDaysInput,
  type ReorderPlanTaskResourcesInput,
  type ReorderPlanTasksInput,
  type RevisitPlanDayInput,
  type TaskStatus,
  type UpdatePlanDayInput_Deserialize,
  type UpdatePlanInput_Deserialize,
  type UpdatePlanTaskInput_Deserialize,
  type UpdatePlanTaskResourceInput_Deserialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function usePlansQuery(filter: PlanFilter_Deserialize = {}) {
  return useQuery({
    queryKey: [...queryKeys.plans, "list", filter],
    queryFn: () => commands.listPlans(filter),
  });
}

export function usePlanCurriculumQuery(
  planId: string | undefined,
  includeDeleted = false,
) {
  return useQuery({
    queryKey: queryKeys.planCurriculum(planId ?? "", includeDeleted),
    enabled: Boolean(planId),
    queryFn: () => commands.getPlanWithCurriculum(planId!, includeDeleted),
  });
}

export function usePlanActivityQuery(planId: string | undefined) {
  return useQuery({
    queryKey: queryKeys.planActivity(planId ?? ""),
    enabled: Boolean(planId),
    queryFn: () => commands.listPlanActivity(planId!),
  });
}

export function useCreatePlanMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreatePlanInput_Deserialize) => commands.createPlan(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useUpdatePlanMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdatePlanInput_Deserialize) => commands.updatePlan(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useDeletePlanMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deletePlan(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useRestorePlanMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restorePlan(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useCreatePlanDayMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreatePlanDayInput_Deserialize) => commands.createPlanDay(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useUpdatePlanDayMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdatePlanDayInput_Deserialize) => commands.updatePlanDay(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useDeletePlanDayMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deletePlanDay(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useRestorePlanDayMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restorePlanDay(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useReorderPlanDaysMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: ReorderPlanDaysInput) => commands.reorderPlanDays(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useCreatePlanTaskMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreatePlanTaskInput_Deserialize) => commands.createPlanTask(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useUpdatePlanTaskMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdatePlanTaskInput_Deserialize) => commands.updatePlanTask(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useDeletePlanTaskMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deletePlanTask(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useRestorePlanTaskMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restorePlanTask(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useReorderPlanTasksMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: ReorderPlanTasksInput) => commands.reorderPlanTasks(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useCreatePlanTaskResourceMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreatePlanTaskResourceInput_Deserialize) =>
      commands.createPlanTaskResource(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useUpdatePlanTaskResourceMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdatePlanTaskResourceInput_Deserialize) =>
      commands.updatePlanTaskResource(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useDeletePlanTaskResourceMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deletePlanTaskResource(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useRestorePlanTaskResourceMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restorePlanTaskResource(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useReorderPlanTaskResourcesMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: ReorderPlanTaskResourcesInput) =>
      commands.reorderPlanTaskResources(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

// --- Phase 4: Enrollment & Execution Queries / Mutations ---

export function useActivePlanSessionsQuery() {
  return useQuery({
    queryKey: [...queryKeys.activePlanSessions],
    queryFn: () => commands.listActivePlanSessions(),
  });
}

export function usePlanEnrollmentsQuery(planId: string | null = null, enabled = true) {
  return useQuery({
    queryKey: queryKeys.planEnrollments(planId),
    enabled,
    queryFn: () => commands.listPlanEnrollments(planId),
  });
}

export function usePlanSessionDetailQuery(sessionId: string | undefined) {
  return useQuery({
    queryKey: queryKeys.planSessionDetail(sessionId ?? ""),
    enabled: Boolean(sessionId),
    queryFn: () => commands.getPlanSessionDetail(sessionId!),
  });
}

export function useEnrollmentSessionsQuery(enrollmentId: string | undefined) {
  return useQuery({
    queryKey: queryKeys.enrollmentSessions(enrollmentId ?? ""),
    enabled: Boolean(enrollmentId),
    queryFn: () => commands.listEnrollmentSessions(enrollmentId!),
  });
}

export function useEnrollInPlanMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (planId: string) => commands.enrollInPlan(planId),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function usePauseEnrollmentMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ enrollmentId, expectedVersion }: { enrollmentId: string; expectedVersion: number }) =>
      commands.pauseEnrollment(enrollmentId, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useResumeEnrollmentMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ enrollmentId, expectedVersion }: { enrollmentId: string; expectedVersion: number }) =>
      commands.resumeEnrollment(enrollmentId, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useCompleteEnrollmentMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ enrollmentId, expectedVersion }: { enrollmentId: string; expectedVersion: number }) =>
      commands.completeEnrollment(enrollmentId, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useAbandonEnrollmentMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ enrollmentId, expectedVersion }: { enrollmentId: string; expectedVersion: number }) =>
      commands.abandonEnrollment(enrollmentId, expectedVersion),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.activeTimer] }),
      ]);
    },
  });
}

export function useStartPlanDaySessionMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ enrollmentId, expectedVersion }: { enrollmentId: string; expectedVersion: number }) =>
      commands.startPlanDaySession(enrollmentId, expectedVersion),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

export function useJumpToPlanDayMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: JumpToPlanDayInput) => commands.jumpToPlanDay(input),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

export function useRevisitPlanDayMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: RevisitPlanDayInput) => commands.revisitPlanDay(input),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

export function useRepeatCurrentDayMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ enrollmentId, expectedVersion }: { enrollmentId: string; expectedVersion: number }) =>
      commands.repeatCurrentDay(enrollmentId, expectedVersion),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

export function useClosePlanDaySessionMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: ClosePlanDaySessionInput_Deserialize) =>
      commands.closePlanDaySession(input),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.activeTimer] }),
      ]);
    },
  });
}

export function useSetPlanTaskStatusMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ taskId, status }: { taskId: string; status: TaskStatus }) =>
      commands.setPlanTaskStatus(taskId, status),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.activeTimer] }),
      ]);
    },
  });
}

export function usePreviewPlanImportMutation() {
  return useMutation({
    mutationFn: ({
      format,
      content,
      overrideTitle,
    }: {
      format: "json" | "csv";
      content: string;
      overrideTitle: string | null;
    }) => commands.previewPlanImport(format, content, overrideTitle),
  });
}

export function useImportPlanMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: {
      format: "json" | "csv";
      content: string;
      overrideTitle: string | null;
      allowDuplicateCopy: boolean;
    }) => commands.importPlan(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.plans] });
    },
  });
}

export function useExportPlanJsonMutation() {
  return useMutation({
    mutationFn: (planId: string) => commands.exportPlanJson(planId),
  });
}

export function useExportPlanCsvMutation() {
  return useMutation({
    mutationFn: (planId: string) => commands.exportPlanCsv(planId),
  });
}
