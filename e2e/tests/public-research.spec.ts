import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { randomUUID } from 'node:crypto'
import { expect, test } from '../src/test.ts'

test('a paused batch can be inspected after a reload without touching its ledger or starting work', async ({ page, project, orx }, info) => {
  const directory = join(orx.root, 'batch-fixture')
  const data = join(orx.root, 'home', '.local', 'share', 'openresearch')
  mkdirSync(directory)
  mkdirSync(data, { recursive: true })
  const file = join(directory, 'state.json')
  const updatedAt = '2030-01-01T00:00:00Z'
  const rounds = Object.fromEntries(Array.from({length: 3}, (_, i) => {
    const runId = randomUUID(), invalid = i === 1
    return [i + 1, {phase:'settled',runId,runIds:[runId],experimentId:randomUUID(),terminal:{at:updatedAt,evidenceStatus:invalid?'invalid':'verified',runStatus:invalid?'failed':'done'}}]
  }))
  const ledger = JSON.stringify({schemaVersion:1,campaignId:'fixture-batch',updatedAt,targetPerTask:5,tasks:{example:{projectId:project.id,blocked:'Paused by fixture supervisor',rounds}}})
  writeFileSync(file,ledger)
  writeFileSync(join(data,`batch-status-${project.id}.json`),JSON.stringify({projectId:project.id,directory}))
  await project.open(page)
  const nav=page.getByRole('navigation',{name:'Workspace',exact:true})
  await expect(nav.getByRole('button',{name:'Experiments',exact:true})).toBeVisible()
  await nav.getByRole('button',{name:'Research',exact:true}).click()
  const home=page.getByRole('main',{name:/Research/})
  await expect(home).toBeVisible()
  const panel=home.getByRole('region',{name:'Batch status'})
  const toggle=home.getByRole('button',{name:'Batch status',exact:true})
  const openPanel=async()=>{if(await toggle.getAttribute('aria-expanded')==='false') await toggle.click()}
  await openPanel()
  await expect(panel.getByText(/Round\s+[\u2066-\u2069]*3[\u2066-\u2069]* settled/i)).toBeVisible()
  await expect(panel.getByText(/Round\s+[\u2066-\u2069]*4[\u2066-\u2069]* not started/i)).toBeVisible()
  await panel.getByRole('button',{name:'Refresh status'}).click()
  await page.reload()
  await openPanel()
  await expect(panel.getByText(/Round\s+[\u2066-\u2069]*4[\u2066-\u2069]* not started/i)).toBeVisible()
  expect(readFileSync(file,'utf8')).toBe(ledger)
  const root=`/api/projects/${project.id}`
  expect((await (await page.request.get(`${root}/runs`)).json()).runs).toHaveLength(0)
  expect((await (await page.request.get(`${root}/experiments`)).json()).experiments).toHaveLength(0)
  const screenshot=info.outputPath('paused-batch.png')
  await panel.screenshot({path:screenshot})
  await info.attach('Paused batch', {path:screenshot,contentType:'image/png'})
})


test('recovery opens the recorded attempt without starting another one', async ({page, project, orx}) => {
  const root=`/api/projects/${project.id}`
  const get=async(path:string)=>{const response=await page.request.get(path);await expect(response).toBeOK();return response.json()}
  const home=join(orx.root,'home'), data=join(home,'.local/share/openresearch')
  const env={HOME:home,XDG_CONFIG_HOME:join(home,'.config'),XDG_DATA_HOME:join(home,'.local/share'),XDG_CACHE_HOME:join(home,'.cache'),TMPDIR:join(orx.root,'tmp'),PATH:'/usr/bin:/bin:/usr/sbin:/sbin',OPENRESEARCH_API_URL:'http://127.0.0.1:1'}
  const repo=(await get('/api/projects')).projects.find((p:{id:string})=>p.id===project.id).repoPath
  expect(repo.startsWith(orx.root+'/')).toBe(true)
  execFileSync(process.env.ORX_E2E_BINARY!,['create-experiment',project.id,'--title','Existing attempt fixture','--run-command','printf fixture'],{cwd:repo,env})
  const experiment=(await get(`${root}/experiments`)).experiments[0]
  const attempt=async()=>{
    const response=await page.request.post('/api/runs',{headers:{origin:orx.url},data:{experimentId:experiment.id,backend:'local'}})
    await expect(response).toBeOK()
    const {run}=await response.json()
    await expect.poll(async()=>(await get(`/api/runs/${run.id}`)).run.status,{timeout:30_000,message:'Local fixture command exits'}).toBe('done')
    return run.id as string
  }
  const original=await attempt(), newer=await attempt()
  const directory=join(orx.root,`fixture-${project.id}`);mkdirSync(directory)
  const file=join(directory,'state.json'); const ledger=JSON.stringify({schemaVersion:1,campaignId:'fixture-pending',updatedAt:'2030-01-01T00:00:00Z',targetPerTask:2,tasks:{trial:{projectId:project.id,blocked:null,rounds:{1:{phase:'await_evidence',terminal:null,runId:original,experimentId:experiment.id}}}}})
  writeFileSync(file,ledger); writeFileSync(join(data,`batch-status-${project.id}.json`),JSON.stringify({projectId:project.id,directory}))
  await project.open(page)
  await page.getByRole('navigation',{name:'Workspace',exact:true}).getByRole('button',{name:'Research',exact:true}).click()
  const homePanel=page.getByRole('main',{name:/Research/});await homePanel.getByRole('button',{name:'Batch status',exact:true}).click()
  await homePanel.getByRole('region',{name:'Batch status'}).getByRole('button',{name:'View run'}).click()
  await expect(page).toHaveURL(url=>{const pane=JSON.parse(url.searchParams.get('pane') || '{}');return pane.experimentId===experiment.id && pane.runId===original})
  expect((await get(`${root}/runs`)).runs.map((r:{id:string})=>r.id).sort()).toEqual([original,newer].sort())
  expect(readFileSync(file,'utf8')).toBe(ledger)
})
