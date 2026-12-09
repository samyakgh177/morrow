import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type ActivityEntityType,
  type AreaFilter_Deserialize,
  type CreateAreaInput_Deserialize,
  type CreateGoalInput_Deserialize,
  type CreateMilestoneInput_Deserialize,
  type CreateProjectInput_Deserialize,
  type GoalFilter_Deserialize,
  type ProjectFilter_Deserialize,
  type UpdateAreaInput_Deserialize,
  type UpdateGoalInput_Deserialize,
  type UpdateMilestoneInput_Deserialize,
  type UpdateProjectInput_Deserialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function useAreasQuery(filter: AreaFilter_Deserialize = {}) {
  return useQuery({
    queryKey: [...queryKeys.areas, filter],
    queryFn: () => commands.listAreas(filter),
  });
}

export function useAreaQuery(areaId: string | undefined) {
  return useQuery({
    queryKey: [...queryKeys.areas, "detail", areaId ?? ""],
    enabled: Boolean(areaId),
    queryFn: () => commands.getArea(areaId!),
  });
}

export function useCreateAreaMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateAreaInput_Deserialize) => commands.createArea(input),
    onSuccess: async (created) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.areas] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("area", created.id)],
        }),
      ]);
    },
  });
}

export function useUpdateAreaMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateAreaInput_Deserialize) => commands.updateArea(input),
    onSuccess: async (updated) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.areas] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("area", updated.id)],
        }),
      ]);
    },
  });
}

export function useDeleteAreaMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deleteArea(id, expectedVersion),
    onSuccess: async (_deleted, vars) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.areas] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("area", vars.id)],
        }),
      ]);
    },
  });
}

export function useRestoreAreaMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restoreArea(id, expectedVersion),
    onSuccess: async (restored) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.areas] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("area", restored.id)],
        }),
      ]);
    },
  });
}

export function useGoalsQuery(filter: GoalFilter_Deserialize = {}) {
  return useQuery({
    queryKey: [...queryKeys.goals, filter],
    queryFn: () => commands.listGoals(filter),
  });
}

export function useGoalQuery(goalId: string | undefined) {
  return useQuery({
    queryKey: queryKeys.goalDetail(goalId ?? ""),
    enabled: Boolean(goalId),
    queryFn: () => commands.getGoal(goalId!),
  });
}

export function useCreateGoalMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateGoalInput_Deserialize) => commands.createGoal(input),
    onSuccess: async (created) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("goal", created.goal.id)],
        }),
      ]);
    },
  });
}

export function useUpdateGoalMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateGoalInput_Deserialize) => commands.updateGoal(input),
    onSuccess: async (updated) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goalDetail(updated.goal.id)] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("goal", updated.goal.id)],
        }),
      ]);
    },
  });
}

export function useDeleteGoalMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deleteGoal(id, expectedVersion),
    onSuccess: async (_deleted, vars) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("goal", vars.id)],
        }),
      ]);
    },
  });
}

export function useRestoreGoalMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restoreGoal(id, expectedVersion),
    onSuccess: async (restored) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goalDetail(restored.goal.id)] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("goal", restored.goal.id)],
        }),
      ]);
    },
  });
}

export function useMilestonesForGoalQuery(goalId: string | undefined, includeDeleted = false) {
  return useQuery({
    queryKey: [...queryKeys.milestonesForGoal(goalId ?? ""), includeDeleted],
    enabled: Boolean(goalId),
    queryFn: () => commands.listMilestonesForGoal(goalId!, includeDeleted),
  });
}

export function useCreateMilestoneMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateMilestoneInput_Deserialize) => commands.createMilestone(input),
    onSuccess: async (milestone) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.milestones] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goalDetail(milestone.goalId)] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("milestone", milestone.id)],
        }),
      ]);
    },
  });
}

export function useUpdateMilestoneMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateMilestoneInput_Deserialize) => commands.updateMilestone(input),
    onSuccess: async (milestone) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.milestones] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goalDetail(milestone.goalId)] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("milestone", milestone.id)],
        }),
      ]);
    },
  });
}

export function useDeleteMilestoneMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deleteMilestone(id, expectedVersion),
    onSuccess: async (milestone, vars) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.milestones] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goalDetail(milestone.goalId)] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("milestone", vars.id)],
        }),
      ]);
    },
  });
}

export function useRestoreMilestoneMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restoreMilestone(id, expectedVersion),
    onSuccess: async (milestone) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.milestones] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goalDetail(milestone.goalId)] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("milestone", milestone.id)],
        }),
      ]);
    },
  });
}

export function useProjectsQuery(filter: ProjectFilter_Deserialize = {}) {
  return useQuery({
    queryKey: [...queryKeys.projects, filter],
    queryFn: () => commands.listProjects(filter),
  });
}

export function useProjectQuery(projectId: string | undefined) {
  return useQuery({
    queryKey: queryKeys.projectDetail(projectId ?? ""),
    enabled: Boolean(projectId),
    queryFn: () => commands.getProject(projectId!),
  });
}

export function useCreateProjectMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateProjectInput_Deserialize) => commands.createProject(input),
    onSuccess: async (created) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("project", created.project.id)],
        }),
      ]);
    },
  });
}

export function useUpdateProjectMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateProjectInput_Deserialize) => commands.updateProject(input),
    onSuccess: async (updated) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.projectDetail(updated.project.id)],
        }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("project", updated.project.id)],
        }),
      ]);
    },
  });
}

export function useDeleteProjectMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deleteProject(id, expectedVersion),
    onSuccess: async (_deleted, vars) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("project", vars.id)],
        }),
      ]);
    },
  });
}

export function useRestoreProjectMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restoreProject(id, expectedVersion),
    onSuccess: async (restored) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.projectDetail(restored.project.id)],
        }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("project", restored.project.id)],
        }),
      ]);
    },
  });
}

export function useLinkGoalProjectMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ goalId, projectId }: { goalId: string; projectId: string }) =>
      commands.linkGoalProject(goalId, projectId),
    onSuccess: async (_data, vars) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goalDetail(vars.goalId)] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projectDetail(vars.projectId)] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("goal", vars.goalId)],
        }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("project", vars.projectId)],
        }),
      ]);
    },
  });
}

export function useUnlinkGoalProjectMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ goalId, projectId }: { goalId: string; projectId: string }) =>
      commands.unlinkGoalProject(goalId, projectId),
    onSuccess: async (_data, vars) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goals] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.goalDetail(vars.goalId)] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projects] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.projectDetail(vars.projectId)] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("goal", vars.goalId)],
        }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.organizationActivity("project", vars.projectId)],
        }),
      ]);
    },
  });
}

export function useOrganizationActivityQuery(
  entityType: ActivityEntityType | undefined,
  entityId: string | undefined,
) {
  return useQuery({
    queryKey: queryKeys.organizationActivity(entityType ?? "", entityId ?? ""),
    enabled: Boolean(entityType && entityId),
    queryFn: () => commands.listOrganizationActivity(entityType!, entityId!),
  });
}
