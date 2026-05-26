import { useState } from 'react'
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query'
import { api } from '@/api/client'
import { Card, CardTitle } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Input } from '@/components/ui/Input'
import { shortAddr, mintUrl } from '@/lib/fmt'

export function ReviewPage() {
  const qc = useQueryClient()
  const { data: items = [] } = useQuery({
    queryKey: ['review'],
    queryFn: api.getReviewQueue,
    refetchInterval: 5000,
  })

  const [sizeInputs, setSizeInputs] = useState<Record<number, string>>({})

  const approveMutation = useMutation({
    mutationFn: ({ id, size_usd }: { id: number; size_usd: number }) =>
      api.approveReview(id, size_usd),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['review'] }),
  })

  const rejectMutation = useMutation({
    mutationFn: (id: number) => api.rejectReview(id),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['review'] }),
  })

  return (
    <div className="p-4 space-y-4">
      <Card>
        <CardTitle>Manual Review Queue ({items.length})</CardTitle>
        {items.length === 0 && (
          <p className="text-gray-500 text-xs py-4 text-center">Queue is empty</p>
        )}
        <div className="space-y-3">
          {items.map((item) => (
            <div key={item.id} className="bg-surface-3 rounded p-3 space-y-2">
              <div className="flex items-center justify-between">
                <a
                  href={mintUrl(item.mint)}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="font-mono text-brand hover:underline text-sm"
                >
                  {shortAddr(item.mint)}
                </a>
                <span className="badge-brand">{item.strategy}</span>
                <span className="text-xs text-gray-500">
                  {new Date(item.created_at).toLocaleString()}
                </span>
              </div>
              <p className="text-xs text-yellow-300">{item.reason}</p>
              {Object.keys(item.snapshot).length > 0 && (
                <details className="text-xs">
                  <summary className="text-gray-400 cursor-pointer">Snapshot</summary>
                  <pre className="mt-1 text-gray-500 overflow-x-auto text-xs bg-surface rounded p-2">
                    {JSON.stringify(item.snapshot, null, 2)}
                  </pre>
                </details>
              )}
              <div className="flex items-end gap-2">
                <div className="w-32">
                  <Input
                    label="Size USD"
                    type="number"
                    placeholder="25"
                    value={sizeInputs[item.id] ?? ''}
                    onChange={(e) =>
                      setSizeInputs((prev) => ({ ...prev, [item.id]: e.target.value }))
                    }
                  />
                </div>
                <Button
                  size="sm"
                  variant="success"
                  loading={approveMutation.isPending}
                  disabled={!sizeInputs[item.id]}
                  onClick={() =>
                    approveMutation.mutate({
                      id: item.id,
                      size_usd: parseFloat(sizeInputs[item.id] ?? '0'),
                    })
                  }
                >
                  Force Buy
                </Button>
                <Button
                  size="sm"
                  variant="danger"
                  loading={rejectMutation.isPending}
                  onClick={() => rejectMutation.mutate(item.id)}
                >
                  Reject
                </Button>
              </div>
            </div>
          ))}
        </div>
      </Card>
    </div>
  )
}
