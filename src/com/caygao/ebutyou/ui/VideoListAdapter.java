package com.caygao.ebutyou.ui;

import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.BaseAdapter;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import com.caygao.ebutyou.api.VideoModels;
import com.caygao.ebutyou.data.ImageLoader;

import java.util.ArrayList;
import java.util.List;

/**
 * YouTube-style feed adapter with ViewHolder recycling (smooth 60 FPS even on Android 2.3).
 * Supports 1-column full-bleed cards on phones and 2-3 column grids on tablets / landscape.
 */
public final class VideoListAdapter extends BaseAdapter {
    public interface OnVideoActionListener {
        void onVideoClick(VideoModels.VideoItem video);
        void onVideoMenuClick(VideoModels.VideoItem video);
    }

    private static final class CardHolder {
        View root;
        FrameLayout thumbFrame;
        ImageView thumb;
        TextView dur;
        FrameLayout avatarWrap;
        TextView initial;
        ImageView avImg;
        TextView title;
        TextView meta;
        EbutIcons.IconView dots;
        VideoModels.VideoItem bound;
    }

    private static final class CompactHolder {
        View root;
        ImageView thumb;
        TextView dur;
        TextView title;
        TextView meta;
        EbutIcons.IconView dots;
        VideoModels.VideoItem bound;
    }

    private final Context ctx;
    private final ImageLoader imageLoader;
    private final OnVideoActionListener listener;
    private final List<VideoModels.VideoItem> items = new ArrayList<VideoModels.VideoItem>();
    private EbutTheme theme;
    private int columns = 1;
    private int cardWidthPx = 480;
    private boolean compactMode = false;

    public VideoListAdapter(Context ctx, ImageLoader imageLoader, EbutTheme theme, OnVideoActionListener listener) {
        this.ctx = ctx;
        this.imageLoader = imageLoader;
        this.theme = theme;
        this.listener = listener;
    }

    public void setTheme(EbutTheme theme) {
        this.theme = theme;
        notifyDataSetChanged();
    }

    public void setLayoutParams(int columns, int containerWidthPx) {
        this.columns = Math.max(1, columns);
        int pad = this.columns > 1 ? CompatUi.dp(ctx, 12) * (this.columns + 1) : 0;
        this.cardWidthPx = Math.max(160, (containerWidthPx - pad) / this.columns);
        notifyDataSetChanged();
    }

    public void setCompactMode(boolean compact) {
        this.compactMode = compact;
        notifyDataSetChanged();
    }

    public void setItems(List<VideoModels.VideoItem> newItems) {
        items.clear();
        if (newItems != null) items.addAll(newItems);
        notifyDataSetChanged();
    }

    public int appendItems(List<VideoModels.VideoItem> more) {
        int added = 0;
        if (more != null && !more.isEmpty()) {
            java.util.HashSet<String> seen = new java.util.HashSet<String>();
            for (int i = 0; i < items.size(); i++) {
                seen.add(items.get(i).id);
            }
            for (int i = 0; i < more.size(); i++) {
                VideoModels.VideoItem v = more.get(i);
                if (v != null && seen.add(v.id)) {
                    items.add(v);
                    added++;
                }
            }
        }
        notifyDataSetChanged();
        return added;
    }

    public List<VideoModels.VideoItem> getItems() {
        return items;
    }

    @Override
    public int getCount() {
        if (items.isEmpty()) return 0;
        if (compactMode) return items.size();
        return (items.size() + columns - 1) / columns;
    }

    @Override
    public Object getItem(int position) {
        return position;
    }

    @Override
    public long getItemId(int position) {
        return position;
    }

    @Override
    public View getView(int rowPos, View convertView, ViewGroup parent) {
        if (compactMode) {
            CompactHolder h;
            if (convertView != null && convertView.getTag() instanceof CompactHolder) {
                h = (CompactHolder) convertView.getTag();
            } else {
                h = createCompactHolder();
                convertView = h.root;
                convertView.setTag(h);
            }
            bindCompact(h, items.get(rowPos));
            return convertView;
        }

        if (columns == 1) {
            CardHolder h;
            if (convertView != null && convertView.getTag() instanceof CardHolder) {
                h = (CardHolder) convertView.getTag();
            } else {
                h = createCardHolder(false);
                convertView = h.root;
                convertView.setTag(h);
            }
            bindCard(h, items.get(rowPos));
            return convertView;
        }

        // Multi-column tablet/landscape grid row
        LinearLayout row;
        CardHolder[] holders;
        if (convertView instanceof LinearLayout && convertView.getTag() instanceof CardHolder[]
                && ((CardHolder[]) convertView.getTag()).length == columns) {
            row = (LinearLayout) convertView;
            holders = (CardHolder[]) convertView.getTag();
        } else {
            row = new LinearLayout(ctx);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setBackgroundColor(theme.bg);
            int p = CompatUi.dp(ctx, 6);
            row.setPadding(p, p, p, p);
            holders = new CardHolder[columns];
            for (int c = 0; c < columns; c++) {
                CardHolder ch = createCardHolder(true);
                LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
                int m = CompatUi.dp(ctx, 6);
                lp.setMargins(m, 0, m, CompatUi.dp(ctx, 8));
                row.addView(ch.root, lp);
                holders[c] = ch;
            }
            row.setTag(holders);
        }
        row.setBackgroundColor(theme.bg);
        for (int c = 0; c < columns; c++) {
            int idx = rowPos * columns + c;
            if (idx < items.size()) {
                holders[c].root.setVisibility(View.VISIBLE);
                bindCard(holders[c], items.get(idx));
            } else {
                holders[c].root.setVisibility(View.INVISIBLE);
                holders[c].bound = null;
            }
        }
        return row;
    }

    private CardHolder createCardHolder(boolean isGrid) {
        final CardHolder h = new CardHolder();
        LinearLayout card = new LinearLayout(ctx);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackgroundColor(theme.bg);
        card.setPadding(0, 0, 0, CompatUi.dp(ctx, isGrid ? 4 : 14));
        card.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                if (listener != null && h.bound != null) listener.onVideoClick(h.bound);
            }
        });
        h.root = card;

        int thumbH = Math.round(cardWidthPx * 9f / 16f);
        h.thumbFrame = new FrameLayout(ctx);
        if (isGrid) {
            CompatUi.setRoundedBg(h.thumbFrame, theme.thumbPlaceholder, 8f, 0, 0);
        } else {
            h.thumbFrame.setBackgroundColor(theme.thumbPlaceholder);
        }
        h.thumb = new ImageView(ctx);
        h.thumb.setScaleType(ImageView.ScaleType.CENTER_CROP);
        h.thumbFrame.addView(h.thumb, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        h.dur = new TextView(ctx);
        h.dur.setTextColor(Color.WHITE);
        h.dur.setTextSize(11f);
        h.dur.setTypeface(Typeface.DEFAULT_BOLD);
        int padH = CompatUi.dp(ctx, 5);
        int padV = CompatUi.dp(ctx, 2);
        h.dur.setPadding(padH, padV, padH, padV);
        FrameLayout.LayoutParams dlp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.BOTTOM | Gravity.RIGHT);
        dlp.setMargins(0, 0, CompatUi.dp(ctx, 8), CompatUi.dp(ctx, 8));
        h.thumbFrame.addView(h.dur, dlp);
        card.addView(h.thumbFrame, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, thumbH));

        LinearLayout info = new LinearLayout(ctx);
        info.setOrientation(LinearLayout.HORIZONTAL);
        info.setGravity(Gravity.TOP);
        int sidePad = isGrid ? CompatUi.dp(ctx, 2) : CompatUi.dp(ctx, 12);
        info.setPadding(sidePad, CompatUi.dp(ctx, 10), sidePad / 2, 0);

        h.avatarWrap = new FrameLayout(ctx);
        int avSz = CompatUi.dp(ctx, 36);
        h.initial = new TextView(ctx);
        h.initial.setTextColor(Color.WHITE);
        h.initial.setTextSize(15f);
        h.initial.setTypeface(Typeface.DEFAULT_BOLD);
        h.initial.setGravity(Gravity.CENTER);
        h.avatarWrap.addView(h.initial, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        h.avImg = new ImageView(ctx);
        h.avImg.setScaleType(ImageView.ScaleType.CENTER_CROP);
        h.avatarWrap.addView(h.avImg, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        LinearLayout.LayoutParams avLp = new LinearLayout.LayoutParams(avSz, avSz);
        avLp.setMargins(0, CompatUi.dp(ctx, 2), CompatUi.dp(ctx, 10), 0);
        info.addView(h.avatarWrap, avLp);

        LinearLayout textCol = new LinearLayout(ctx);
        textCol.setOrientation(LinearLayout.VERTICAL);
        h.title = new TextView(ctx);
        h.title.setTextSize(isGrid ? 14f : 15f);
        h.title.setTypeface(Typeface.DEFAULT_BOLD);
        h.title.setMaxLines(2);
        h.title.setEllipsize(TextUtils.TruncateAt.END);
        textCol.addView(h.title);

        h.meta = new TextView(ctx);
        h.meta.setTextSize(12f);
        h.meta.setMaxLines(2);
        h.meta.setEllipsize(TextUtils.TruncateAt.END);
        h.meta.setPadding(0, CompatUi.dp(ctx, 3), 0, 0);
        textCol.addView(h.meta);
        info.addView(textCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        h.dots = new EbutIcons.IconView(ctx, EbutIcons.DOTS, theme.textSecondary);
        h.dots.setPadding(CompatUi.dp(ctx, 4), CompatUi.dp(ctx, 4), CompatUi.dp(ctx, 4), CompatUi.dp(ctx, 4));
        h.dots.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                if (listener != null && h.bound != null) listener.onVideoMenuClick(h.bound);
            }
        });
        info.addView(h.dots, new LinearLayout.LayoutParams(CompatUi.dp(ctx, 32), CompatUi.dp(ctx, 32)));

        card.addView(info);
        return h;
    }

    private void bindCard(CardHolder h, VideoModels.VideoItem v) {
        h.bound = v;
        h.root.setBackgroundColor(theme.bg);
        int thumbH = Math.round(cardWidthPx * 9f / 16f);
        ViewGroup.LayoutParams tlp = h.thumbFrame.getLayoutParams();
        if (tlp.height != thumbH) {
            tlp.height = thumbH;
            h.thumbFrame.setLayoutParams(tlp);
        }
        imageLoader.load(v.thumbnailUrl, h.thumb, Math.min(cardWidthPx, 640));

        if (v.durationText.length() > 0) {
            h.dur.setVisibility(View.VISIBLE);
            h.dur.setText(v.durationText);
            int badgeBg = v.isLive ? Color.parseColor("#E5002B") : Color.argb(210, 0, 0, 0);
            CompatUi.setRoundedBg(h.dur, badgeBg, 4f, 0, 0);
        } else {
            h.dur.setVisibility(View.GONE);
        }

        CompatUi.setCircleBg(h.avatarWrap, CompatUi.avatarColorForName(v.channel));
        h.initial.setText(v.channel.length() > 0 ? v.channel.substring(0, 1).toUpperCase() : "?");
        if (v.channelAvatarUrl.length() > 0) {
            h.avImg.setVisibility(View.VISIBLE);
            imageLoader.loadCircle(v.channelAvatarUrl, h.avImg, 96);
        } else {
            h.avImg.setTag(null);
            h.avImg.setImageBitmap(null);
            h.avImg.setVisibility(View.GONE);
        }

        h.title.setText(v.title);
        h.title.setTextColor(theme.textPrimary);
        h.meta.setText(v.metaLine());
        h.meta.setTextColor(theme.textSecondary);
        h.dots.setColor(theme.textSecondary);
    }

    private CompactHolder createCompactHolder() {
        final CompactHolder h = new CompactHolder();
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setBackgroundColor(theme.bg);
        row.setGravity(Gravity.CENTER_VERTICAL);
        int p = CompatUi.dp(ctx, 10);
        row.setPadding(p, CompatUi.dp(ctx, 6), p, CompatUi.dp(ctx, 6));
        row.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                if (listener != null && h.bound != null) listener.onVideoClick(h.bound);
            }
        });
        h.root = row;

        int tw = CompatUi.dp(ctx, 136);
        int th = CompatUi.dp(ctx, 77);
        FrameLayout frame = new FrameLayout(ctx);
        frame.setBackgroundColor(theme.thumbPlaceholder);
        h.thumb = new ImageView(ctx);
        h.thumb.setScaleType(ImageView.ScaleType.CENTER_CROP);
        frame.addView(h.thumb, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        h.dur = new TextView(ctx);
        h.dur.setTextColor(Color.WHITE);
        h.dur.setTextSize(10f);
        h.dur.setTypeface(Typeface.DEFAULT_BOLD);
        h.dur.setPadding(CompatUi.dp(ctx, 4), CompatUi.dp(ctx, 1), CompatUi.dp(ctx, 4), CompatUi.dp(ctx, 1));
        FrameLayout.LayoutParams dlp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.BOTTOM | Gravity.RIGHT);
        dlp.setMargins(0, 0, CompatUi.dp(ctx, 4), CompatUi.dp(ctx, 4));
        frame.addView(h.dur, dlp);
        row.addView(frame, new LinearLayout.LayoutParams(tw, th));

        LinearLayout textCol = new LinearLayout(ctx);
        textCol.setOrientation(LinearLayout.VERTICAL);
        textCol.setPadding(CompatUi.dp(ctx, 10), 0, CompatUi.dp(ctx, 4), 0);
        h.title = new TextView(ctx);
        h.title.setTextSize(13.5f);
        h.title.setTypeface(Typeface.DEFAULT_BOLD);
        h.title.setMaxLines(2);
        h.title.setEllipsize(TextUtils.TruncateAt.END);
        textCol.addView(h.title);

        h.meta = new TextView(ctx);
        h.meta.setTextSize(11.5f);
        h.meta.setMaxLines(2);
        h.meta.setEllipsize(TextUtils.TruncateAt.END);
        h.meta.setPadding(0, CompatUi.dp(ctx, 3), 0, 0);
        textCol.addView(h.meta);
        row.addView(textCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        h.dots = new EbutIcons.IconView(ctx, EbutIcons.DOTS, theme.textSecondary);
        h.dots.setPadding(CompatUi.dp(ctx, 4), CompatUi.dp(ctx, 4), CompatUi.dp(ctx, 4), CompatUi.dp(ctx, 4));
        h.dots.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) {
                if (listener != null && h.bound != null) listener.onVideoMenuClick(h.bound);
            }
        });
        row.addView(h.dots, new LinearLayout.LayoutParams(CompatUi.dp(ctx, 32), CompatUi.dp(ctx, 32)));
        return h;
    }

    private void bindCompact(CompactHolder h, VideoModels.VideoItem v) {
        h.bound = v;
        h.root.setBackgroundColor(theme.bg);
        imageLoader.load(v.thumbnailUrl, h.thumb, 320);
        if (v.durationText.length() > 0) {
            h.dur.setVisibility(View.VISIBLE);
            h.dur.setText(v.durationText);
            CompatUi.setRoundedBg(h.dur, v.isLive ? Color.parseColor("#E5002B") : Color.argb(210, 0, 0, 0), 3f, 0, 0);
        } else {
            h.dur.setVisibility(View.GONE);
        }
        h.title.setText(v.title);
        h.title.setTextColor(theme.textPrimary);
        h.meta.setText(v.metaLine());
        h.meta.setTextColor(theme.textSecondary);
        h.dots.setColor(theme.textSecondary);
    }
}
