
import { signTransaction } from "@stellar/freighter-api";

export async function signTransactionWithFreighter(
  transactionXdr: string,
  opts: {
    networkPassphrase?: string;
    address?: string;
  } = {},
): Promise<{ signedTxXdr: string; signerAddress: string }> {
  const result = await signTransaction(transactionXdr, opts);

  if ("error" in result && result.error) {
    throw new Error(String(result.error));
  }

  return {
    signedTxXdr: result.signedTxXdr,
    signerAddress: result.signerAddress,
  };
}
