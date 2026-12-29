// sales-analysis 业务流程 composable
// 拆分自 sales-analysis/index.vue（P14 批 2 I-3 ）
// 业务领域：销售分析（编辑目标 + 导出报表 + 排名类型切换）
// 行为完全保持一致（仅结构重构）
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { isDialogDismissal } from '@/utils/monitor';
import { ElMessageBox } from 'element-plus';
import { msg } from '@/utils/message';
import { triggerBlobDownload } from '@/utils/export';
import {
  getSalesTargetList,
  updateSalesTarget,
  exportSalesAnalysisReport,
} from '@/api/sales-analysis';
import { logger } from '@/utils/logger';
import { i18n } from '@/i18n';
import { useSa } from './useSa';

/** 销售分析业务流程 composable（编辑目标 + 导出报表 + 排名类型切换） */
export const useSaProc = () => {
  // 编辑目标（ P3-18 修复：拉取目标列表 + prompt 输入新金额 + 调用 updateSalesTarget）
  const handleEditTarget = async () => {
    try {
      const res = await getSalesTargetList();
      const targets = res.data || [];
      if (!targets.length) {
        msg.warning('noSalesTargetToEdit');
        return;
      }
      // 取最近一个周期目标进行编辑（多目标场景可后续扩展为选择式对话框）
      const target = targets[0];
      const { value } = await ElMessageBox.prompt(
        i18n.global.t('salesAnalysis.message.editTargetPrompt', {
          period: target.period,
          amount: target.target_amount,
        }),
        i18n.global.t('salesAnalysis.message.editTargetTitle'),
        {
          inputValue: String(target.target_amount),
          inputValidator: (v: string) =>
            (!isNaN(Number(v)) && Number(v) >= 0) ||
            i18n.global.t('salesAnalysis.message.targetAmountInvalid'),
        }
      );
      await updateSalesTarget(target.period, {
        target_amount: Number(value),
      });
      msg.success('updateSuccess');
    } catch (error) {
      if (!isDialogDismissal(error)) {
        logger.error(i18n.global.t('salesAnalysis.message.editTargetFailedLog'), error);
        if (!isGlobalErrorShown(error)) {
          msg.error('editTargetFailed');
        }
      }
    }
  };

  // 导出报表
  const handleExport = async () => {
    try {
      const res = await exportSalesAnalysisReport();
      triggerBlobDownload(
        res as Blob,
        `${i18n.global.t('salesAnalysis.message.exportFilename')}.xlsx`
      );
      msg.success('exportSuccess');
    } catch (error) {
      logger.error(i18n.global.t('salesAnalysis.message.exportFailedLog'), error);
    }
  };

  // 产品排名类型切换：更新 productRankType + 重新拉取数据
  const handleProductRankTypeChange = (v: string, sa: ReturnType<typeof useSa>) => {
    sa.productRankType = v;
    sa.getProductRanking();
  };

  // 客户排名类型切换：更新 customerRankType + 重新拉取数据
  const handleCustomerRankTypeChange = (v: string, sa: ReturnType<typeof useSa>) => {
    sa.customerRankType = v;
    sa.getCustomerRanking();
  };

  return {
    handleEditTarget,
    handleExport,
    handleProductRankTypeChange,
    handleCustomerRankTypeChange,
  };
};
