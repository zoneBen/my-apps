<script setup lang="ts">
import { RouterLink } from 'vue-router'
</script>


<template>
  <div class="container tutorial-shell">
    <header class="tutorial-hero glass-panel">
      <div class="eyebrow">Integration Guides · 接入教程</div>
      <h1>接入教程</h1>
      <p class="tutorial-lead">
        AppHub 的接入分为两条相互独立的路径：一条面向 <strong>AI 助手 / CI / 自动化脚本</strong>，
        通过 Open API 上传并创建发布草稿；另一条面向 <strong>被托管的客户端程序</strong>，
        通过 AppKey 调用心跳、升级、开屏广告与安全通知协议。请根据你的角色进入对应教程。
      </p>
      <div class="tutorial-quick tutorial-quick--hub">
        <RouterLink to="/tutorials/ai-publish" class="quick-card">
          <span class="quick-card__index">01</span>
          <div>
            <strong>AI 助手发布教程</strong>
            <span>从创建 API Key、上传制品（文件 / 分片 / 外链）、创建发布草稿，到人工审核发布与自动发布的完整步骤。</span>
            <span class="quick-card__meta">凭据：Open API Key（ahk_） · 接口：/api/v1/open/*</span>
          </div>
          <span class="quick-card__arrow" aria-hidden="true">→</span>
        </RouterLink>
        <RouterLink to="/tutorials/client-integration" class="quick-card">
          <span class="quick-card__index quick-card__index--blue">02</span>
          <div>
            <strong>程序接入教程</strong>
            <span>客户端通过产品 AppKey 接入安装注册、心跳、卸载上报、升级检查、开屏广告、安全通知与签名的完整规范。</span>
            <span class="quick-card__meta">凭据：产品 AppKey（ak_） · 接口：/api/v1/client/*</span>
          </div>
          <span class="quick-card__arrow" aria-hidden="true">→</span>
        </RouterLink>
      </div>
    </header>

    <section class="tut-card tutorial-compare">
      <div class="eyebrow">Choose Your Path</div>
      <h2>两条路径的边界</h2>
      <p>
        两套教程面向不同角色、使用不同凭据与不同接口前缀，<strong>凭据互不通用</strong>。
        先确认你的身份，再进入对应教程，避免混用 Key 或调用错误的接口组。
      </p>
      <div class="tut-table-wrap">
        <table>
          <thead>
            <tr>
              <th>对比维度</th>
              <th>AI 助手发布教程</th>
              <th>程序接入教程</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td>适用对象</td>
              <td>AI 助手、CI 流水线、运维脚本</td>
              <td>手机 APP、PC 程序、CLI、固件/镜像内置的更新代理</td>
            </tr>
            <tr>
              <td>使用凭据</td>
              <td>Open API Key（<code>ahk_...</code>），<code>Authorization: Bearer</code></td>
              <td>产品 AppKey（<code>ak_...</code>），<code>X-App-Key</code> 请求头</td>
            </tr>
            <tr>
              <td>接口前缀</td>
              <td><code>/api/v1/open/*</code></td>
              <td><code>/api/v1/client/*</code></td>
            </tr>
            <tr>
              <td>核心目标</td>
              <td>查询/创建产品草稿、上传或外链制品、创建发布草稿；具备 <code>releases:publish</code> 时可发布</td>
              <td>上报安装与心跳、检查升级、获取开屏广告与安全通知、卸载上报</td>
            </tr>
            <tr>
              <td>不会涉及</td>
              <td>心跳、升级检查、广告/通知下发、管理端会话</td>
              <td>上传/发布产品、管理 API Key、管理端会话</td>
            </tr>
            <tr>
              <td>安全默认值</td>
              <td>默认“仅草稿”Key，人工审核后发布</td>
              <td>AppSecret 内置于客户端视为低敏感；制品完整性依赖 SHA-256 与可选签名</td>
            </tr>
          </tbody>
        </table>
      </div>
      <div class="tut-note">
        <strong>提示：</strong>如果你是管理员，需要先在后台创建产品与 API Key：
        <RouterLink to="/admin" class="boundary-link" style="margin-left: 6px">进入管理后台 →</RouterLink>
      </div>
    </section>
  </div>
</template>
