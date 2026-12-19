/*
SlimeWar an Ataxx Clone
Copyright (C) 2006 Michael Levin

This program is free software; you can redistribute it and/or
modify it under the terms of the GNU General Public License
as published by the Free Software Foundation; either version 2
of the License, or (at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with this program; if not, write to the Free Software
Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston, MA  02110-1301, USA.
*/
/**********************************
 *    stats.h                     *
 *    Michael Levin               *
 *    November 2006               *
 **********************************/

/*
  Contains the specific defines for stats.c
 */

#ifndef STATS_H
#define STATS_H

void initstats();
void domove(Pos from,Pos to,int turn,int time);
int redomove();
int undomove();
void rmforwardmvs();
void deinitstats();
int gettype(int turn);
void settype(int turn,int t);
int getnumslimes(int turn);
int getnumempty();
void changenumslimes(int turn,int num);
void setdepth(int turn,int depth);
void addtime(int turn,int time);
int getdepth(int turn);
int gettime(int turn);
int is_draw();
#endif
